//! Words that jump out of the board and fade away: what a pop earned, and the start of the round.

use bevy::prelude::*;

use crate::{
    despawn_screen,
    game::{playing::TilesPoppedEvent, view::View, GameState},
    menu::settings::GameConfig,
    sfx::Sfx,
    SystemState,
};

use super::board::conversions::area_rect;

pub fn action_text_plugin(app: &mut App) {
    app.add_observer(show_pop)
        .add_systems(OnEnter(GameState::Playing), show_go)
        .add_systems(Update, animate)
        .add_systems(OnExit(SystemState::Game), despawn_screen::<ActionText>);
}

#[derive(Component)]
struct ActionText {
    age: f32,
    start: Vec2,
    /// How far it is above that.
    above: f32,
    half_width: f32,
}

const SECONDS: f32 = 1.2;
const RISE: f32 = 50.;
/// In front of the eggs, including the ones flying away.
const Z: f32 = 700.;

pub const AREA_COLOR: Color = Color::srgb(1., 0.88, 0.3);
pub const COMBO_COLOR: Color = Color::srgb(1., 0.62, 0.23);
const GO_COLOR: Color = Color::srgb(0.45, 0.95, 0.6);

fn spawn(commands: &mut Commands, text: String, color: Color, size: f32, start: Vec2, above: f32) {
    let font = TextFont {
        font_size: FontSize::Px(size),
        ..default()
    };
    commands
        .spawn((
            ActionText {
                age: 0.,
                start,
                above,
                // the font's letters are 0.6 times as wide as their size
                half_width: text.len() as f32 * size * 0.3,
            },
            Text2d::new(text.clone()),
            font.clone(),
            TextColor(color),
            Transform::from_scale(Vec3::splat(0.)),
        ))
        // Text2dShadow has the same depth as its text, and sometimes ends up in front of it.
        .with_child((
            Text2d::new(text),
            font,
            TextColor(Color::BLACK),
            Transform::from_xyz(2., -3., -1.),
        ));
}

fn show_pop(popped: On<TilesPoppedEvent>, mut commands: Commands, config: Res<GameConfig>) {
    if popped.late {
        return;
    }
    let center = area_rect(&popped.area, &config).center();

    // bigger areas and longer combos get bigger words
    let size = 32. + popped.area_points.min(20) as f32;
    let text = format!("AREA +{}", popped.area_points);
    spawn(&mut commands, text, AREA_COLOR, size, center, 0.);

    if popped.combo > 0 {
        let combo_size = 38. + 2. * popped.combo.min(10) as f32;
        let text = format!("{} COMBO +{}", popped.combo, popped.combo_points);
        let above = (size + combo_size) * 0.6;
        spawn(&mut commands, text, COMBO_COLOR, combo_size, center, above);
    }
}

fn show_go(mut commands: Commands, mut sfx: MessageWriter<Sfx>) {
    let text = "GO!".to_string();
    spawn(&mut commands, text, GO_COLOR, 160., Vec2::ZERO, 0.);
    sfx.write(Sfx::Go);
}

fn animate(
    mut commands: Commands,
    time: Res<Time>,
    view: Res<View>,
    mut texts: Query<(Entity, &mut ActionText, &mut Transform, &Children)>,
    mut colors: Query<&mut TextColor>,
) {
    for (entity, mut text, mut transform, shadow) in &mut texts {
        text.age += time.delta_secs();
        let progress = text.age / SECONDS;
        if progress >= 1. {
            commands.entity(entity).despawn();
            continue;
        }

        // overshoots a little before it settles
        let scale = EaseFunction::BackOut.sample_clamped((progress / 0.2).min(1.));
        let rise = RISE * EaseFunction::CubicOut.sample_clamped(progress);
        let mut position = view.to_screen(text.start) + Vec2::Y * (text.above + rise);
        // near the side of a narrow screen it would be cut off
        let room = (view.size.x / 2. - text.half_width).max(0.);
        position.x = position.x.clamp(-room, room);
        transform.translation = view.to_world(position).extend(Z);
        transform.rotation = view.upright;
        transform.scale = Vec3::new(scale, scale, 1.);

        let alpha = ((1. - progress) / 0.4).min(1f32);
        for entity in std::iter::once(entity).chain(shadow.iter()) {
            if let Ok(mut color) = colors.get_mut(entity) {
                color.0.set_alpha(alpha);
            }
        }
    }
}
