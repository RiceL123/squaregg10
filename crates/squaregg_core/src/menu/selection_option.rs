use bevy::{picking::hover::Hovered, prelude::*, ui_widgets::Button, window::PrimaryWindow};

use crate::{despawn_screen, SystemState};

use super::{apply_menu_action, MenuButtonAction, MenuState, OnMainMenuScreen, CAN_QUIT};

pub fn selection_option(app: &mut App) {
    app.add_systems(OnEnter(SystemState::Menu), setup_selection_option)
        .add_systems(OnExit(SystemState::Menu), despawn_screen::<SelectionButton>)
        .add_systems(
            Update,
            (
                button_system_mouse,
                button_system_keyboard,
                selected_option_system,
                animate_selected_option,
            )
                .chain()
                .run_if(in_state(SystemState::Menu)),
        );
}

#[derive(Component)]
struct SelectedOptionEgg {
    x_translation_anchor: f32,
}

#[derive(Component)]
pub struct SelectionButton(pub MenuButtonAction);

fn setup_selection_option(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands
        .spawn((
            SelectionButton(MenuButtonAction::Play),
            Node {
                display: Display::Flex,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                // column_gap: Val::Px(40.),
                height: Val::Percent(100.),
                width: Val::Percent(100.),
                ..Default::default()
            },
            UiTransform::from_translation(Val2::px(300., -180.)),
            // covers the whole menu, so let the pointer through to the buttons
            Pickable::IGNORE,
            ZIndex(i32::MAX),
            Visibility::Visible,
            BackgroundColor(Color::srgba(0.2, 0.0, 0.1, 0.3)),
        ))
        .with_children(|parent| {
            let egg = asset_server.load("egg.png");
            parent.spawn((
                SelectedOptionEgg {
                    x_translation_anchor: 250.,
                },
                ImageNode::new(egg.clone()),
                Pickable::IGNORE,
                UiTransform::from_translation(Val2::px(250., 0.)),
                Node {
                    height: Val::Px(80.),
                    width: Val::Px(80.),
                    ..default()
                },
                Visibility::Visible,
                // ImageBundle {
                //     image: UiImage {
                //         texture: ),
                //         ..default()
                //     },
                // style: Style {
                //     left: Val::Px(250.),
                //     height: Val::Px(80.),
                //     width: Val::Px(80.),
                //     ..Default::default()
                // },
                // },
            ));
            parent.spawn((
                SelectedOptionEgg {
                    x_translation_anchor: -250.,
                },
                ImageNode::new(egg.clone()),
                Pickable::IGNORE,
                UiTransform::from_translation(Val2::px(-250., 0.)),
                Node {
                    height: Val::Px(80.),
                    width: Val::Px(80.),
                    ..default()
                },
                Visibility::Visible,
            ));
        });
}

const NORMAL_BUTTON: Color = Color::srgb(0.15, 0.15, 0.15);
const HOVERED_BUTTON: Color = Color::srgb(0.25, 0.25, 0.25);

// The button under the mouse becomes the selected one
fn button_system_mouse(
    buttons: Query<(&Hovered, &MenuButtonAction), (Changed<Hovered>, With<Button>)>,
    mut selected_button: Single<&mut SelectionButton>,
) {
    for (hovered, menu_action) in &buttons {
        if hovered.get() {
            selected_button.0 = menu_action.clone();
        }
    }
}

fn button_system_keyboard(
    keys: Res<ButtonInput<KeyCode>>,
    curr_menu_state: Res<State<MenuState>>,
    app_exit_events: MessageWriter<AppExit>,
    menu_state: ResMut<NextState<MenuState>>,
    game_state: ResMut<NextState<SystemState>>,
    mut selected_option: Single<&mut SelectionButton>,
    menu: Query<Entity, With<OnMainMenuScreen>>,
    commands: Commands,
) {
    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space) {
        apply_menu_action(
            curr_menu_state,
            &selected_option.0.clone(),
            app_exit_events,
            menu_state,
            game_state,
            selected_option,
            menu,
            commands,
        );
        return;
    }

    match curr_menu_state.get() {
        MenuState::Main | MenuState::IntroSequence => {
            let mut button_order = vec![
                MenuButtonAction::Play,
                MenuButtonAction::Settings,
                MenuButtonAction::About,
            ];
            if CAN_QUIT {
                button_order.push(MenuButtonAction::Quit);
            }

            if let Some(curr_index) = button_order
                .iter()
                .position(|mba| *mba == selected_option.0)
            {
                if keys.just_pressed(KeyCode::ArrowUp) || keys.just_pressed(KeyCode::KeyW) {
                    selected_option.0 = button_order
                        [(curr_index + button_order.len() - 1) % button_order.len()]
                    .clone();

                    // let thingo = buttons.iter().next().unwrap();
                    // // println!("left: {:?}", buttons.iter().next().unwrap().3.left);
                    // println!("top: {:?}", thingo.3.top);
                    // println!("left: {:?}", thingo.3.left);
                    // println!("translation: {:?}", thingo.0.translation);
                    // // println!("left: {:?}", thingo.3.left);
                }

                if keys.just_pressed(KeyCode::ArrowDown) || keys.just_pressed(KeyCode::KeyS) {
                    selected_option.0 =
                        button_order[(curr_index + 1) % button_order.len()].clone();
                }
            }
        }
        _ => {}
    }
}

fn selected_option_system(
    mut buttons: Query<
        (
            &ComputedNode,
            &UiGlobalTransform,
            &mut BackgroundColor,
            &MenuButtonAction,
        ),
        With<Button>,
    >,
    window: Single<&Window, With<PrimaryWindow>>,
    selection_option: Single<(&mut UiTransform, &SelectionButton), Without<Button>>,
) {
    let (mut selection_transform, selection) = selection_option.into_inner();

    for (node, button_transform, mut bg_color, menu_action) in &mut buttons {
        if *menu_action == selection.0 {
            // The selection node is centered in the window, so move it by the button's distance
            // from there. Buttons have no size or position until their first layout.
            if !node.is_empty() {
                let center = button_transform.translation * node.inverse_scale_factor();
                let offset = center - window.size() / 2.;
                selection_transform.translation = Val2::px(offset.x, offset.y);
            }

            bg_color.set_if_neq(BackgroundColor(HOVERED_BUTTON));
        } else {
            bg_color.set_if_neq(BackgroundColor(NORMAL_BUTTON));
        }
    }
}

fn animate_selected_option(
    time: Res<Time>,
    mut query: Query<(&mut UiTransform, &SelectedOptionEgg)>,
) {
    for (mut transform, egg) in &mut query {
        let x = egg.x_translation_anchor.signum() * 15.0 * f32::sin(time.elapsed_secs() * 4.)
            + egg.x_translation_anchor;
        transform.translation = Val2::px(x, 0.);
    }
}
