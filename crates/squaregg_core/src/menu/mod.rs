use bevy::{
    picking::hover::Hovered,
    prelude::*,
    ui_widgets::{Activate, ActivateOnPress, Button},
};
use selection_option::SelectionButton;

use crate::{despawn_screen, SystemState};

mod about;
mod selection_option;
pub(crate) mod settings;

pub fn menu_plugin(app: &mut App) {
    app.init_state::<MenuState>()
        .add_systems(Startup, load_images)
        .add_systems(OnEnter(SystemState::Menu), menu_setup)
        .add_systems(
            OnExit(SystemState::Menu),
            despawn_screen::<OnMainMenuScreen>,
        )
        .add_systems(OnEnter(MenuState::Loading), main_menu_setup)
        .add_systems(OnExit(MenuState::Main), despawn_screen::<OnMainMenuScreen>)
        .add_plugins((
            settings::settings_plugin,
            about::about_plugin,
            selection_option::selection_option,
        ))
        .add_systems(
            Update,
            menu_intro_animation.run_if(in_state(MenuState::IntroSequence)),
        )
        .add_systems(
            Update,
            check_squarea_loaded.run_if(in_state(MenuState::Loading)),
        )
        .add_observer(menu_action);
}

#[derive(Resource)]
pub struct MenuImages {
    // egg: Handle<Image>,
    squarea_chan: Handle<Image>,
}

#[derive(Clone, Copy, Default, Eq, PartialEq, Debug, Hash, States)]
pub enum MenuState {
    Loading,
    IntroSequence,
    Main,
    Settings,
    About,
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

fn check_squarea_loaded(
    menu_image: Res<MenuImages>,
    asset_server: Res<AssetServer>,
    mut menu_state: ResMut<NextState<MenuState>>,
    // mut ev_writer: EventWriter<MenuIntroEvent>,
    mut commands: Commands,
) {
    match asset_server.load_state(menu_image.squarea_chan.id()) {
        bevy::asset::LoadState::Loaded => {
            // ev_writer.send(MenuIntroEvent);
            commands.insert_resource(MenuIntroSequenceTimer(Timer::from_seconds(
                3.,
                TimerMode::Once,
            )));
            menu_state.set(MenuState::IntroSequence)
        }
        _ => {}
    }
}

fn menu_setup(mut menu_state: ResMut<NextState<MenuState>>) {
    menu_state.set(MenuState::Loading);
}

#[derive(Component)]
pub struct OnMainMenuScreen;

// All actions that can be triggered from a button click
#[derive(Component, Eq, PartialEq, Clone)]
pub enum MenuButtonAction {
    Play,
    Settings,
    About,
    Quit,
    MainMenu,
}

// Quitting in the browser would only leave a frozen canvas behind.
const CAN_QUIT: bool = cfg!(not(target_arch = "wasm32"));

#[derive(Component)]
struct BackgroundImage;

#[derive(Component)]
struct ButtonContainer;

fn main_menu_setup(mut commands: Commands, menu_res: Res<MenuImages>) {
    commands
        .spawn((OnMainMenuScreen, background()))
        .with_children(|background| {
            background
                .spawn(menu_art_container())
                .with_children(|art_container| {
                    let squarea_chan = cover_image(menu_res);
                    art_container.spawn((BackgroundImage, squarea_chan));
                });
            background
                .spawn((ButtonContainer, buttons_container()))
                .with_children(|button_container| {
                    spawn_button(button_container, MenuButtonAction::Play, "Play");
                    spawn_button(button_container, MenuButtonAction::Settings, "Settings");
                    spawn_button(button_container, MenuButtonAction::About, "About");
                    if CAN_QUIT {
                        spawn_button(button_container, MenuButtonAction::Quit, "Quit");
                    }
                });
        });
}

fn menu_action(
    activate: On<Activate>,
    actions: Query<&MenuButtonAction>,
    curr_menu_state: Res<State<MenuState>>,
    commands: Commands,
    app_exit_events: MessageWriter<AppExit>,
    menu_state: ResMut<NextState<MenuState>>,
    game_state: ResMut<NextState<SystemState>>,
    menu: Query<Entity, With<OnMainMenuScreen>>,
    selected_button: Single<&mut SelectionButton>,
) {
    if let Ok(menu_button_action) = actions.get(activate.entity) {
        apply_menu_action(
            curr_menu_state,
            menu_button_action,
            app_exit_events,
            menu_state,
            game_state,
            selected_button,
            menu,
            commands,
        );
    }
}

pub fn apply_menu_action(
    curr_menu_state: Res<State<MenuState>>,
    menu_button_action: &MenuButtonAction,
    mut app_exit_events: MessageWriter<AppExit>,
    mut menu_state: ResMut<NextState<MenuState>>,
    mut game_state: ResMut<NextState<SystemState>>,
    mut selected_button: Single<&mut SelectionButton>,
    menu: Query<Entity, With<OnMainMenuScreen>>,
    commands: Commands,
) {
    match menu_button_action {
        MenuButtonAction::Quit => {
            app_exit_events.write(AppExit::Success);
        }
        MenuButtonAction::Play => {
            game_state.set(SystemState::Game);
            menu_state.set(MenuState::Disabled);
        }
        MenuButtonAction::Settings => {
            if *curr_menu_state.get() == MenuState::IntroSequence {
                despawn_screen(menu, commands);
            }
            selected_button.0 = MenuButtonAction::MainMenu;
            menu_state.set(MenuState::Settings)
        }
        MenuButtonAction::MainMenu => {
            selected_button.0 = MenuButtonAction::Play;
            menu_state.set(MenuState::Loading)
        }
        MenuButtonAction::About => {
            if *curr_menu_state.get() == MenuState::IntroSequence {
                despawn_screen(menu, commands);
            }
            selected_button.0 = MenuButtonAction::MainMenu;
            menu_state.set(MenuState::About)
        }
    }
}

pub fn spawn_button(parent: &mut ChildSpawnerCommands<'_>, component: impl Component, text: &str) {
    parent
        .spawn((
            component,
            Button,
            ActivateOnPress,
            Hovered::default(),
            Node {
                width: Val::Px(300.0),
                height: Val::Px(80.0),
                border: UiRect::all(Val::Px(5.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                padding: UiRect::all(Val::Px(5.)),
                border_radius: BorderRadius::all(Val::Px(10.)),
                ..default()
            },
            BorderColor::all(Color::BLACK),
        ))
        .with_child(default_text_style(text));
}

fn background() -> Node {
    Node {
        display: Display::Flex,
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        column_gap: Val::Px(40.),
        // not percentages: those would let the cover image's full size stretch the whole menu
        height: Val::Vh(100.),
        width: Val::Vw(100.),
        ..default()
    }
}

// fn background() -> NodeBundle {
//     NodeBundle {
//         style: Style {
//             display: Display::Flex,
//             flex_direction: FlexDirection::Row,
//             align_items: AlignItems::Center,
//             justify_content: JustifyContent::Center,
//             column_gap: Val::Px(40.),
//             height: Val::Percent(100.),
//             width: Val::Percent(100.),
//             ..Default::default()
//         },
//         z_index: ZIndex::Global(i32::MIN),
//         background_color: Color::srgba(0., 0.2, 0.2, 0.0).into(),
//         ..Default::default()
//     }
// }

fn menu_art_container() -> Node {
    Node {
        display: Display::Flex,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        column_gap: Val::Px(40.),
        height: Val::Percent(100.),
        width: Val::Percent(40.),
        ..Default::default()
    }
}

// fn menu_art_container() -> NodeBundle {
//     NodeBundle {
//         style: Style {
//             display: Display::Flex,
//             align_items: AlignItems::Center,
//             justify_content: JustifyContent::Center,
//             column_gap: Val::Px(40.),
//             height: Val::Percent(100.),
//             width: Val::Percent(40.),
//             ..Default::default()
//         },
//         z_index: ZIndex::Global(i32::MIN),
//         background_color: Color::srgb(0.2, 0.0, 0.2).into(),
//         ..Default::default()
//     }
// }

fn cover_image(images: Res<MenuImages>) -> (ImageNode, Node) {
    (
        ImageNode::new(images.squarea_chan.clone()),
        Node {
            height: Val::Percent(100.),
            ..default()
        },
    )

    // ImageBundle {
    //     image: UiImage {
    //         texture: images.squarea_chan.clone(),
    //         color: Color::default().with_alpha(0.9),
    //         ..default()
    //     },
    //     style: Style {
    //         height: Val::Percent(100.),
    //         width: Val::Auto,
    //         ..Default::default()
    //     },
    //     ..Default::default()
    // }
}

fn buttons_container() -> Node {
    Node {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        row_gap: Val::Px(40.),
        height: Val::Percent(100.),
        width: Val::Auto,
        ..Default::default()
    }
}

fn default_text_style(text: &str) -> Text {
    Text::new(text)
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
