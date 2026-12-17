//! The buttons beside the score: one goes home, the other opens the menu like Escape does.

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::{
    despawn_screen,
    game::{
        go_home,
        scrubber::{is_scrubbing, ScrubberSystems},
        view::{HudPosition, Pressing},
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
        .add_systems(OnExit(SystemState::Game), despawn_screen::<HudButton>)
        .add_systems(
            Update,
            // the results have their own buttons
            press
                .after(ScrubberSystems)
                .run_if(not(is_scrubbing))
                .run_if(in_state(GameState::Starting).or_else(in_state(GameState::Playing)))
                .run_if(no_menu),
        );
}

#[derive(Component, Clone, Copy)]
enum HudButton {
    Home,
    Menu,
}

/// How far the score has to move over for the buttons.
pub const WIDTH: f32 = 2. * BUTTON_WIDTH;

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
    for (button, icon, left) in [
        (HudButton::Home, house(), 0.),
        (HudButton::Menu, lines(), BUTTON_WIDTH),
    ] {
        commands.spawn((
            button,
            Mesh2d(meshes.add(icon)),
            MeshMaterial2d(material.clone()),
            HudPosition {
                side: -1.,
                offset: Vec2::new(left, HUD_HEIGHT),
                stretch: None,
            },
        ));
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
    buttons: Query<(&HudButton, &GlobalTransform)>,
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
    let pressed = buttons.iter().find(|(_, transform)| {
        let on_button = transform.affine().inverse();
        area.contains(on_button.transform_point3(position.extend(0.)).xy())
    });

    match pressed {
        Some((HudButton::Home, _)) => commands.run_system_cached(go_home),
        Some((HudButton::Menu, _)) => menu_state.set(MenuState::InRound),
        None => return,
    }
    sfx.write(Sfx::Select);
}
