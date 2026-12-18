//! Where everyone is pointing and what they have selected, drawn for everyone but the player:
//! that's the others in versus, and everyone in a replay.

use std::collections::BTreeMap;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::{view::View, GameState};

pub fn pointers_plugin(app: &mut App) {
    app.init_resource::<OwnPointer>()
        .init_resource::<OtherPointers>()
        .add_systems(
            Update,
            (
                add_and_remove,
                move_cursors.after(add_and_remove),
                show_selections.after(add_and_remove),
            )
                .run_if(in_state(GameState::Playing)),
        )
        .add_systems(OnEnter(GameState::Starting), clear)
        .add_systems(OnExit(GameState::Playing), clear);
}

/// In world units, which are the same for everyone as the board is always in the middle.
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Pointer {
    pub x: f32,
    pub y: f32,
    /// Left, bottom, right and top.
    pub selection: Option<[f32; 4]>,
}

impl Pointer {
    /// Whole units are precise enough, and shorter to send and save.
    pub fn new(position: Vec2, selection: Option<Rect>) -> Self {
        Self {
            x: position.x.round(),
            y: position.y.round(),
            selection: selection
                .map(|r| [r.min.x, r.min.y, r.max.x, r.max.y].map(|side| side.round())),
        }
    }

    pub fn position(&self) -> Vec2 {
        Vec2::new(self.x, self.y)
    }

    pub fn rect(&self) -> Option<Rect> {
        self.selection
            .map(|[left, bottom, right, top]| Rect::new(left, bottom, right, top))
    }
}

#[derive(Resource, Default)]
pub struct OwnPointer(pub Pointer);

/// By player number.
#[derive(Resource, Default)]
pub struct OtherPointers(pub BTreeMap<i32, Pointer>);

/// A bot in a slot of a versus room has the number of the slot plus this. A bot that plays alone has
/// just this.
pub const BOT: i32 = 100;

pub fn player_name(player: i32) -> String {
    match player {
        BOT => "Bot".to_string(),
        _ if player > BOT => format!("Bot {}", player - BOT),
        _ => format!("P{player}"),
    }
}

#[derive(Component)]
struct PointerCursor(i32);

#[derive(Component)]
struct PointerSelection(i32);

/// In front of the eggs, also the ones that fly away.
const CURSOR_Z: f32 = 600.;
const SELECTION_Z: f32 = -2.5;
const TAG_HEIGHT: f32 = 22.;
const TAG_LETTER: f32 = 11.;
/// So that the number of the egg below it can be read.
const TAG_ALPHA: f32 = 0.45;
/// Pointers arrive a few times per second, so the cursors glide from one place to the next.
const GLIDE: f32 = 18.;

/// Bright, unlike the eggs, and in an order in which the first few are easy to tell apart. A bot in a
/// slot has the colour of that slot.
pub fn player_color(player: i32) -> Color {
    const HUES: [f32; 8] = [165., 320., 55., 205., 0., 270., 110., 235.];
    let slot = if player > BOT { player - BOT } else { player };
    let hue = HUES[(slot - 1).rem_euclid(HUES.len() as i32) as usize];
    Color::hsl(hue, 0.85, 0.68)
}

fn clear(
    mut commands: Commands,
    mut pointers: ResMut<OtherPointers>,
    drawn: Query<Entity, Or<(With<PointerCursor>, With<PointerSelection>)>>,
) {
    pointers.0.clear();
    for entity in &drawn {
        commands.entity(entity).despawn();
    }
}

fn add_and_remove(
    mut commands: Commands,
    pointers: Res<OtherPointers>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    cursors: Query<(Entity, &PointerCursor)>,
    selections: Query<(Entity, &PointerSelection)>,
) {
    let drawn = cursors.iter().map(|(entity, cursor)| (entity, cursor.0));
    let selections = selections.iter().map(|(entity, s)| (entity, s.0));
    for (entity, player) in drawn.chain(selections) {
        if !pointers.0.contains_key(&player) {
            commands.entity(entity).despawn();
        }
    }

    for (&player, pointer) in &pointers.0 {
        if cursors.iter().any(|(_, cursor)| cursor.0 == player) {
            continue;
        }

        let color = player_color(player);
        let mut arrow = |tip: Vec2, left: Vec2, right: Vec2, color: Color, z: f32| {
            (
                Mesh2d(meshes.add(Triangle2d::new(tip, left, right))),
                MeshMaterial2d(materials.add(color)),
                Transform::from_xyz(0., 0., z),
            )
        };
        let outline = arrow(
            Vec2::new(-3., 7.),
            Vec2::new(-3., -35.),
            Vec2::new(27., -23.),
            Color::BLACK,
            0.,
        );
        let fill = arrow(Vec2::ZERO, Vec2::Y * -27., Vec2::new(19., -19.), color, 1.);
        let name = player_name(player);
        let tag_size = Vec2::new(name.len() as f32 * TAG_LETTER + 12., TAG_HEIGHT);
        let tag = Vec3::new(15. + tag_size.x / 2., -36., 2.);

        commands
            .spawn((
                PointerCursor(player),
                Visibility::default(),
                Transform::from_translation(pointer.position().extend(CURSOR_Z)),
            ))
            .with_children(|cursor| {
                cursor.spawn(outline);
                cursor.spawn(fill);
                cursor.spawn((
                    Sprite::from_color(color.with_alpha(TAG_ALPHA), tag_size),
                    Transform::from_translation(tag),
                ));
                cursor.spawn((
                    Text2d::new(name),
                    TextFont {
                        font_size: FontSize::Px(18.),
                        ..default()
                    },
                    TextColor(Color::BLACK),
                    Transform::from_translation(tag + Vec3::Z * 2.),
                ));
            });
        commands.spawn((
            PointerSelection(player),
            Sprite::from_color(color.with_alpha(0.45), Vec2::ONE),
            Visibility::Hidden,
        ));
    }
}

fn move_cursors(
    time: Res<Time>,
    pointers: Res<OtherPointers>,
    view: Res<View>,
    mut cursors: Query<(&PointerCursor, &mut Transform)>,
) {
    for (cursor, mut transform) in &mut cursors {
        transform.rotation = view.upright;
        if let Some(pointer) = pointers.0.get(&cursor.0) {
            let target = pointer.position().extend(CURSOR_Z);
            transform
                .translation
                .smooth_nudge(&target, GLIDE, time.delta_secs());
        }
    }
}

fn show_selections(
    time: Res<Time>,
    pointers: Res<OtherPointers>,
    mut selections: Query<(&PointerSelection, &mut Transform, &mut Visibility)>,
) {
    for (selection, mut transform, mut visibility) in &mut selections {
        let Some(rect) = pointers.0.get(&selection.0).and_then(Pointer::rect) else {
            *visibility = Visibility::Hidden;
            continue;
        };

        let (center, size) = (rect.center().extend(SELECTION_Z), rect.size().extend(1.));
        if *visibility == Visibility::Hidden {
            *visibility = Visibility::Visible;
            *transform = Transform::from_translation(center).with_scale(size);
        } else {
            let delta = time.delta_secs();
            transform.translation.smooth_nudge(&center, GLIDE, delta);
            transform.scale.smooth_nudge(&size, GLIDE, delta);
        }
    }
}
