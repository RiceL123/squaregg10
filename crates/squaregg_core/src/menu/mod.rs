use bevy::{input_focus::AutoFocus, prelude::*, ui_widgets::Activate};

use crate::{
    button::{button_list, button_size, spawn_button, COMPACT_BUTTON_SIZE},
    despawn_screen,
    eggs::EggImages,
    game::{
        coop, go_home,
        session::{random_map, Session},
    },
    layout::{Arranged, Layout},
    route::{OpenRoute, Route},
    SystemState,
};

mod about;
mod how_to_play;
mod in_round;
pub(crate) mod maps;
mod replays;
pub(crate) mod settings;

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
        .add_systems(
            OnExit(SystemState::Menu),
            despawn_screen::<OnMainMenuScreen>,
        )
        .add_systems(OnEnter(MenuState::Loading), main_menu_setup)
        .add_systems(OnExit(MenuState::Main), despawn_screen::<OnMainMenuScreen>)
        .add_plugins((
            settings::settings_plugin,
            about::about_plugin,
            how_to_play::how_to_play_plugin,
            in_round::in_round_plugin,
            maps::maps_plugin,
            replays::replays_plugin,
        ))
        .add_systems(
            Update,
            menu_intro_animation
                .run_if(in_state(MenuState::IntroSequence))
                .run_if(nothing_chosen),
        )
        .add_systems(
            Update,
            check_squarea_loaded
                .run_if(in_state(MenuState::Loading))
                .run_if(nothing_chosen),
        )
        .add_observer(menu_action);
}

#[derive(Resource)]
pub struct MenuImages {
    squarea_chan: Handle<Image>,
}

#[derive(Clone, Copy, Default, Eq, PartialEq, Debug, Hash, States)]
pub enum MenuState {
    Loading,
    IntroSequence,
    Main,
    HowToPlay,
    Maps,
    Coop,
    Replays,
    Settings,
    About,
    /// On top of a running round. The settings and how to play can be opened from there too.
    InRound,
    #[default]
    Disabled,
}

#[derive(Resource)]
pub struct MenuIntroSequenceTimer(Timer);

fn load_images(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.insert_resource(MenuImages {
        squarea_chan: asset_server.load("squaregg-chan.png"),
    });
}

/// A button that was pressed in this very frame mustn't be overruled by the intro.
fn nothing_chosen(next: Res<NextState<MenuState>>) -> bool {
    matches!(*next, NextState::Unchanged)
}

fn check_squarea_loaded(
    menu_image: Res<MenuImages>,
    asset_server: Res<AssetServer>,
    mut menu_state: ResMut<NextState<MenuState>>,
    mut commands: Commands,
) {
    match asset_server.load_state(menu_image.squarea_chan.id()) {
        bevy::asset::LoadState::Loaded => {
            commands.insert_resource(MenuIntroSequenceTimer(Timer::from_seconds(
                3.,
                TimerMode::Once,
            )));
            menu_state.set(MenuState::IntroSequence)
        }
        _ => {}
    }
}

fn menu_setup(
    coop: Res<coop::Status>,
    mut open: ResMut<OpenRoute>,
    mut map: ResMut<maps::MapToShow>,
    mut menu_state: ResMut<NextState<MenuState>>,
) {
    let route = open.0.take();
    // a round that ended like this should say so
    if matches!(*coop, coop::Status::Failed(_)) {
        menu_state.set(MenuState::Coop);
        return;
    }
    menu_state.set(match route.unwrap_or(Route::Menu) {
        Route::Menu => MenuState::Loading,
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
        Route::Coop => MenuState::Coop,
        Route::Replays | Route::Replay => MenuState::Replays,
        Route::Settings => MenuState::Settings,
        Route::About => MenuState::About,
    });
}

#[derive(Component)]
pub struct OnMainMenuScreen;

// All actions that can be triggered from a button click
#[derive(Component, Clone, Copy)]
pub enum MenuButtonAction {
    Play,
    HowToPlay,
    Maps,
    Coop,
    Replays,
    Settings,
    About,
    Quit,
    /// Back from another screen.
    MainMenu,
    /// Closes the menu on top of a round.
    Resume,
    /// Leaves the round.
    Home,
}

// Quitting in the browser would only leave a frozen canvas behind.
const CAN_QUIT: bool = cfg!(not(target_arch = "wasm32"));

#[derive(Component)]
struct BackgroundImage;

#[derive(Component)]
struct ButtonContainer;

const BUTTON_COUNT: usize = 7 + CAN_QUIT as usize;
const BUTTON_GAP: f32 = 16.;

/// The width of the art, divided by its height.
const ART_ASPECT: f32 = 2045. / 1909.;

fn main_menu_setup(mut commands: Commands, menu_res: Res<MenuImages>) {
    commands
        .spawn((OnMainMenuScreen, Arranged::new(background)))
        .with_children(|background| {
            background
                .spawn(Arranged::new(menu_art_container))
                .with_children(|art_container| {
                    art_container.spawn((
                        BackgroundImage,
                        ImageNode::new(menu_res.squarea_chan.clone()),
                        Arranged::new(cover_image),
                    ));
                });
            background
                .spawn((ButtonContainer, button_list(BUTTON_COUNT, BUTTON_GAP)))
                .with_children(|button_container| {
                    let play = (MenuButtonAction::Play, AutoFocus);
                    spawn_button(button_container, play, COMPACT_BUTTON_SIZE, "Play");
                    for (action, text) in [
                        (MenuButtonAction::HowToPlay, "How to play"),
                        (MenuButtonAction::Maps, "Maps"),
                        (MenuButtonAction::Coop, "Co-op"),
                        (MenuButtonAction::Replays, "Replays"),
                        (MenuButtonAction::Settings, "Settings"),
                        (MenuButtonAction::About, "About"),
                    ] {
                        spawn_button(button_container, action, COMPACT_BUTTON_SIZE, text);
                    }
                    if CAN_QUIT {
                        spawn_button(
                            button_container,
                            MenuButtonAction::Quit,
                            COMPACT_BUTTON_SIZE,
                            "Quit",
                        );
                    }
                });
        });
}

fn menu_action(
    activate: On<Activate>,
    actions: Query<&MenuButtonAction>,
    curr_menu_state: Res<State<MenuState>>,
    mut commands: Commands,
    mut app_exit_events: MessageWriter<AppExit>,
    mut menu_state: ResMut<NextState<MenuState>>,
    system_state: Res<State<SystemState>>,
    mut game_state: ResMut<NextState<SystemState>>,
    mut session: ResMut<Session>,
    menu: Query<Entity, With<OnMainMenuScreen>>,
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
            game_state.set(SystemState::Game);
            menu_state.set(MenuState::Disabled);
        }
        MenuButtonAction::MainMenu => menu_state.set(match system_state.get() {
            SystemState::Game => MenuState::InRound,
            _ => MenuState::Loading,
        }),
        MenuButtonAction::Resume => menu_state.set(MenuState::Disabled),
        MenuButtonAction::Home => commands.run_system_cached(go_home),
        _ => {
            // leaving the main menu cleans it up, but it's already there while the art loads and
            // during the intro
            if *curr_menu_state.get() != MenuState::Main {
                despawn_screen(menu, commands);
            }
            menu_state.set(match action {
                MenuButtonAction::HowToPlay => MenuState::HowToPlay,
                MenuButtonAction::Maps => MenuState::Maps,
                MenuButtonAction::Coop => MenuState::Coop,
                MenuButtonAction::Replays => MenuState::Replays,
                MenuButtonAction::Settings => MenuState::Settings,
                _ => MenuState::About,
            });
        }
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
    let button = button_size(COMPACT_BUTTON_SIZE, layout);
    let room = match layout.portrait {
        true => {
            let buttons = BUTTON_COUNT as f32 * (button.y + BUTTON_GAP);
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

fn menu_intro_animation(
    time: Res<Time>,
    mut timer: ResMut<MenuIntroSequenceTimer>,
    mut bg_query: Query<&mut UiTransform, (Without<ButtonContainer>, With<BackgroundImage>)>,
    mut buttons_query: Query<&mut UiTransform, (With<ButtonContainer>, Without<BackgroundImage>)>,
    mut menu_state: ResMut<NextState<MenuState>>,
    mut commands: Commands,
) {
    timer.0.tick(time.delta());

    if timer.0.just_finished() {
        commands.remove_resource::<MenuIntroSequenceTimer>();
        menu_state.set(MenuState::Main);
        return;
    }

    let offset = timer.0.remaining_secs() * 100.;

    for mut transform in &mut bg_query {
        transform.translation = Val2::px(-offset, 0.);
    }

    for mut transform in &mut buttons_query {
        transform.translation = Val2::px(offset, 0.);
    }
}
