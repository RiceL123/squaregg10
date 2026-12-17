//! The buttons beside the score: one goes home, another opens the menu, and in a replay there is one that
//! leads back to where it was opened. They are there for as long as the score is, also when the round is
//! over, and they always work then.

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::{
    game::{
        go_home,
        replay::{LeaveReplay, Playback},
        scrubber::{is_scrubbing, ScrubberSystems},
        session::{Mode, Session},
        view::{place_hud, HudPosition, Pressing},
        GameState,
    },
    menu::{no_menu, MenuState},
    sfx::Sfx,
    warm_up::WarmUp,
    SystemState,
};

use super::HUD_HEIGHT;

pub fn hud_buttons_plugin(app: &mut App) {
    app.add_systems(Startup, warm_up)
        .add_systems(OnEnter(SystemState::Game), spawn)
        .add_systems(
            Update,
            (
                line_up.before(place_hud),
                press
                    .after(ScrubberSystems)
                    .run_if(not(is_scrubbing))
                    .run_if(no_menu),
            )
                .run_if(in_state(SystemState::Game)),
        );
}

#[derive(Component, Clone, Copy, PartialEq)]
#[require(DespawnOnExit::<SystemState>(SystemState::Game))]
enum HudButton {
    Back,
    Home,
    Menu,
}

/// Whatever is beside the buttons, and moves over for them.
#[derive(Component)]
pub struct BesideButtons;

const BUTTON_WIDTH: f32 = 44.;
const ICON_WIDTH: f32 = 28.;
/// A finger needs more room than the icons take up.
const PRESS_HEIGHT: f32 = 66.;
const COLOR: Color = Color::srgb(0.75, 0.75, 0.77);

fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let material = materials.add(COLOR);
    for (button, icon) in [
        (HudButton::Back, arrow()),
        (HudButton::Home, house()),
        (HudButton::Menu, lines()),
    ] {
        commands.spawn((
            button,
            Mesh2d(meshes.add(icon)),
            MeshMaterial2d(material.clone()),
            // line_up puts them beside each other
            HudPosition {
                side: -1.,
                offset: Vec2::new(0., HUD_HEIGHT),
                stretch: None,
            },
        ));
    }
}

/// A round can become a replay, and the other way around, without leaving the game in between.
fn line_up(
    session: Res<Session>,
    playback: Res<Playback>,
    game_state: Res<State<GameState>>,
    mut buttons: Query<(&HudButton, &mut HudPosition, &mut Visibility)>,
    mut beside: Query<&mut HudPosition, (With<BesideButtons>, Without<HudButton>)>,
) {
    let is_over = *game_state.get() == GameState::Finished;
    let is_replay = matches!(session.mode, Mode::Replay(_));
    let has_back = is_replay && playback.way_back(is_over).is_some();
    let move_to = |position: &mut Mut<HudPosition>, place: usize| {
        let left = place as f32 * BUTTON_WIDTH;
        if position.offset.x != left {
            position.offset.x = left;
        }
    };
    let first = has_back as usize;
    for (button, mut position, mut visibility) in &mut buttons {
        let (place, is_there) = match button {
            HudButton::Back => (0, has_back),
            HudButton::Home => (first, true),
            HudButton::Menu => (first + 1, true),
        };
        move_to(&mut position, place);
        visibility.set_if_neq(match is_there {
            true => Visibility::Inherited,
            false => Visibility::Hidden,
        });
    }
    for mut position in &mut beside {
        move_to(&mut position, first + 2);
    }
}

fn warm_up(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let material = MeshMaterial2d(materials.add(COLOR));
    commands.spawn((WarmUp, Mesh2d(meshes.add(lines())), material));
}

fn lines() -> Mesh {
    let line = |y: f32| Rect::new(0., y - 2., ICON_WIDTH, y + 2.);
    icon(&[], &[line(-9.), line(0.), line(9.)])
}

fn arrow() -> Mesh {
    let head = [Vec2::new(0., 0.), Vec2::new(14., -12.), Vec2::new(14., 12.)];
    icon(&head, &[Rect::new(14., -3.5, ICON_WIDTH, 3.5)])
}

fn house() -> Mesh {
    let roof = [
        Vec2::new(0., -1.),
        Vec2::new(ICON_WIDTH, -1.),
        Vec2::new(ICON_WIDTH / 2., 13.),
    ];
    let walls = [
        Rect::new(4., -12., 11., -1.),
        Rect::new(17., -12., 24., -1.),
        // above the door
        Rect::new(11., -4., 17., -1.),
    ];
    icon(&roof, &walls)
}

/// From triangles, whose corners go around counterclockwise, and rectangles.
fn icon(triangles: &[Vec2], rectangles: &[Rect]) -> Mesh {
    let mut corners: Vec<Vec2> = triangles.to_vec();
    let mut indices: Vec<u16> = (0..corners.len() as u16).collect();
    for rectangle in rectangles {
        let first = corners.len() as u16;
        let (min, max) = (rectangle.min, rectangle.max);
        corners.extend([min, Vec2::new(max.x, min.y), max, Vec2::new(min.x, max.y)]);
        indices.extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
    }

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        corners
            .iter()
            .map(|corner| [corner.x, corner.y, 0.])
            .collect::<Vec<_>>(),
    )
    // not needed here, but Bevy's own shapes have them, and with the same vertices they share a pipeline
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 0., 1.]; corners.len()])
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0., 0.]; corners.len()])
    .with_inserted_indices(Indices::U16(indices))
}

fn press(
    mut commands: Commands,
    pressing: Pressing,
    buttons: Query<(&HudButton, &GlobalTransform, &Visibility)>,
    mut menu_state: ResMut<NextState<MenuState>>,
    mut sfx: MessageWriter<Sfx>,
) {
    if !pressing.just_pressed() {
        return;
    }
    let Some(position) = pressing.pressed_at() else {
        return;
    };
    let center = Vec2::X * ICON_WIDTH / 2.;
    let area = Rect::from_center_size(center, Vec2::new(BUTTON_WIDTH, PRESS_HEIGHT));
    let pressed = buttons.iter().find(|(_, transform, visibility)| {
        let on_button = transform.affine().inverse();
        **visibility != Visibility::Hidden
            && area.contains(on_button.transform_point3(position.extend(0.)).xy())
    });

    match pressed {
        Some((HudButton::Back, ..)) => commands.trigger(LeaveReplay),
        Some((HudButton::Home, ..)) => commands.run_system_cached(go_home),
        Some((HudButton::Menu, ..)) => menu_state.set(MenuState::InRound),
        None => return,
    }
    sfx.write(Sfx::Select);
}
