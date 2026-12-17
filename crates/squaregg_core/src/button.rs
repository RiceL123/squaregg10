//! The buttons used on every screen. Bevy's input focus is the selection: hovering, the arrow keys
//! and a gamepad move it, the button widget itself handles clicks, Enter and Space, and the
//! selected button gets an egg on each side.

use bevy::{
    ecs::system::SystemParam,
    input_focus::{tab_navigation::TabIndex, AutoFocus, FocusCause, InputFocus},
    picking::hover::Hovered,
    prelude::*,
    ui_widgets::{Activate, ActivateOnPress, Button},
    window::{CursorIcon, PrimaryWindow, SystemCursorIcon},
};

use crate::{
    controls::Rebinding,
    eggs::EggImages,
    gamepad::{HeldDirection, Stick},
    layout::{Arranged, Layout},
    menu::slide_in::SlideIn,
    sfx::Sfx,
};

pub fn button_plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            // while a control is being changed, every key and button belongs to that
            (select_hovered, select_with_keys, go_back)
                .chain()
                .run_if(not(resource_exists::<Rebinding>)),
            mark_selected,
            place_eggs,
        )
            .chain(),
    )
    .add_systems(Update, point_at_buttons)
    .add_observer(|_: On<Activate>, mut sfx: MessageWriter<Sfx>| {
        sfx.write(Sfx::Select);
    });
}

pub const NORMAL_BUTTON: Color = Color::srgb(0.15, 0.15, 0.15);
pub const SELECTED_BUTTON: Color = Color::srgb(0.25, 0.25, 0.25);

const EGG_SIZE: f32 = 80.;
/// Between an egg and the inside of the button's border.
const EGG_GAP: f32 = 65.;
/// How far the eggs move to either side.
const EGG_BOB: f32 = 15.;
/// Where they would have to be smaller than this, they are left out.
const SMALLEST_EGG: f32 = 36.;

pub const BUTTON_SIZE: Vec2 = Vec2::new(300., 62.);
/// Between two columns of buttons.
pub const COLUMN_GAP: f32 = 16.;

/// An egg beside the selected button, on the left (-1) or the right (1).
#[derive(Component)]
struct SideEgg(f32);

/// On a phone every button is as high as a finger needs, and no wider than there is room for.
pub fn button_size(size: Vec2, layout: &Layout) -> Vec2 {
    if !layout.is_phone() {
        return size;
    }
    let width = match layout.portrait {
        true => size.x.min(layout.ui_size.x - 40.),
        // two have to fit beside each other
        false => (0.8 * size.x).min(layout.ui_size.x / 2. - 20.),
    };
    Vec2::new(width, BUTTON_SIZE.y)
}

/// What to put many buttons in: they are below each other, or in two columns on a phone on its
/// side.
pub fn button_list(count: usize, gap: f32) -> Arranged {
    button_columns(count, gap, |layout| if layout.is_low() { 2 } else { 1 })
}

pub fn button_columns(
    count: usize,
    gap: f32,
    columns: impl Fn(&Layout) -> usize + Send + Sync + 'static,
) -> Arranged {
    Arranged::new(move |layout| Node {
        display: Display::Grid,
        // the second column goes on where the first one ends, like the arrow keys do
        grid_auto_flow: GridAutoFlow::Column,
        grid_template_rows: RepeatedGridTrack::auto(count.div_ceil(columns(layout)) as u16),
        row_gap: Val::Px(gap),
        column_gap: Val::Px(COLUMN_GAP),
        ..default()
    })
}

/// How a button looks, with whatever is on it in the middle.
pub fn button_node(size: Vec2) -> Node {
    Node {
        width: Val::Px(size.x),
        height: Val::Px(size.y),
        border: UiRect::all(Val::Px(5.)),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        border_radius: BorderRadius::all(Val::Px(10.)),
        ..default()
    }
}

/// `action` is what tells the buttons apart when one is activated. Add `AutoFocus` to it to make
/// the button the one that starts out selected.
pub fn spawn_button(
    parent: &mut ChildSpawnerCommands<'_>,
    action: impl Bundle,
    size: Vec2,
    text: impl Into<String>,
) {
    let node = move |layout: &Layout| button_node(button_size(size, layout));
    parent
        .spawn((action, button(node)))
        .with_child((Text::new(text), TextLayout::justify(Justify::Center)));
}

/// What a screen ends with. B on a gamepad presses it too.
pub fn spawn_back_button(parent: &mut ChildSpawnerCommands<'_>, action: impl Bundle) {
    spawn_button(parent, (action, GoesBack), BUTTON_SIZE, "Back");
}

/// What is on the right of a row.
#[derive(Component)]
pub struct RowValue;

/// A button for something that has a value: the name is on the left and the value on the right, so that
/// a list of them is easy to look through, and doesn't look like the buttons that lead somewhere.
pub fn spawn_row(
    parent: &mut ChildSpawnerCommands<'_>,
    action: impl Bundle,
    size: impl Fn(&Layout) -> Vec2 + Send + Sync + 'static,
    name: impl Into<String>,
    value: impl Into<String>,
) {
    let node = move |layout: &Layout| Node {
        justify_content: JustifyContent::SpaceBetween,
        column_gap: Val::Px(10.),
        padding: UiRect::horizontal(Val::Px(12.)),
        ..button_node(size(layout))
    };
    parent.spawn((action, button(node))).with_children(|row| {
        row.spawn(Text::new(name));
        row.spawn((
            RowValue,
            Text::new(value),
            TextLayout::justify(Justify::Right),
        ));
    });
}

/// A button without anything on it.
pub fn button(node: impl Fn(&Layout) -> Node + Send + Sync + 'static) -> impl Bundle {
    (
        Button,
        ActivateOnPress,
        Hovered::default(),
        // a finger doesn't hover, so pressing a button selects it too
        TabIndex(0),
        Arranged::new(node),
        BackgroundColor(NORMAL_BUTTON),
        BorderColor::all(Color::BLACK),
    )
}

/// For a button that does something else with left and right than going to the next column. It shows
/// itself that it's selected, without eggs.
#[derive(Component, Default)]
pub struct UsesLeftRight;

/// For a button in a grid that is read line by line, where the next one isn't below it. Up and down
/// go to the closest one there.
#[derive(Component)]
pub struct InGrid;

/// For the button that leads back from a screen. B on a gamepad presses it, whichever one is selected.
#[derive(Component)]
pub struct GoesBack;

/// The mouse is a hand on everything that can be pressed, like on other pages.
fn point_at_buttons(
    mut commands: Commands,
    buttons: Query<&Hovered>,
    window: Single<Entity, With<PrimaryWindow>>,
    mut was_on_button: Local<bool>,
) {
    let on_button = buttons.iter().any(Hovered::get);
    if on_button != *was_on_button {
        *was_on_button = on_button;
        let icon = match on_button {
            true => SystemCursorIcon::Pointer,
            false => SystemCursorIcon::Default,
        };
        commands.entity(*window).insert(CursorIcon::System(icon));
    }
}

/// What is pressed to move between the buttons.
#[derive(SystemParam)]
pub struct MenuKeys<'w, 's> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    gamepads: Query<'w, 's, &'static Gamepad>,
    stick: Res<'w, Stick>,
    held: Res<'w, HeldDirection>,
}

impl MenuKeys<'_, '_> {
    fn pressed(&self, button: GamepadButton) -> bool {
        self.gamepads.iter().any(|pad| pad.just_pressed(button))
    }

    fn moved(&self, arrow: KeyCode, letter: KeyCode, button: GamepadButton) -> bool {
        self.keys.any_just_pressed([arrow, letter])
            || self.pressed(button)
            || self.stick.just_pressed(button)
            || self.held.again() == Some(button)
    }

    pub fn left(&self) -> bool {
        self.moved(KeyCode::ArrowLeft, KeyCode::KeyA, GamepadButton::DPadLeft)
    }

    pub fn right(&self) -> bool {
        self.moved(KeyCode::ArrowRight, KeyCode::KeyD, GamepadButton::DPadRight)
    }
}

/// Only when the mouse moves. A button that turns up where it happens to be isn't what the player
/// wants to press with Enter.
fn select_hovered(
    mut moves: MessageReader<CursorMoved>,
    buttons: Query<(Entity, &Hovered), With<Button>>,
    mut focus: ResMut<InputFocus>,
    mut sfx: MessageWriter<Sfx>,
) {
    if moves.read().count() == 0 {
        return;
    }
    for (button, hovered) in &buttons {
        if hovered.get() && focus.get() != Some(button) {
            focus.set(button, FocusCause::Navigated);
            sfx.write(Sfx::Move);
        }
    }
}

fn select_with_keys(
    mut commands: Commands,
    keys: MenuKeys,
    first: Query<Entity, (With<Button>, With<AutoFocus>)>,
    buttons: Query<&UiGlobalTransform, With<Button>>,
    uses_left_right: Query<(), With<UsesLeftRight>>,
    in_grid: Query<(), With<InGrid>>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    mut focus: ResMut<InputFocus>,
    mut sfx: MessageWriter<Sfx>,
) {
    let up = keys.moved(KeyCode::ArrowUp, KeyCode::KeyW, GamepadButton::DPadUp);
    let down = keys.moved(KeyCode::ArrowDown, KeyCode::KeyS, GamepadButton::DPadDown);
    let (left, right) = (keys.left(), keys.right());

    let Some(selected) = focus.get().filter(|entity| buttons.contains(*entity)) else {
        // clicking beside the buttons takes the focus away from them
        if let (true, Some(first)) = (up || down, first.iter().next()) {
            focus.set(first, FocusCause::Navigated);
            sfx.write(Sfx::Move);
        }
        return;
    };

    if keys.pressed(GamepadButton::South) {
        commands.trigger(Activate { entity: selected });
        return;
    }

    let screen = parents.root_ancestor(selected);
    let all: Vec<Entity> = children
        .iter_descendants_depth_first(screen)
        .filter(|entity| buttons.contains(*entity))
        .collect();

    let closest_in_line = || {
        let distance = |button: &Entity| {
            let [from, to] = buttons.get_many([selected, *button]).ok()?;
            let offset = to.translation - from.translation;
            let ahead = if down { offset.y } else { -offset.y };
            (ahead > 1.).then_some((*button, (ahead.round(), offset.x.abs())))
        };
        let places = all.iter().filter_map(distance);
        places
            .min_by(|(_, a), (_, b)| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)))
            .map(|(button, _)| button)
    };
    // from the last one to the first and the other way around, but not while a direction is held
    let end = if down { all.first() } else { all.last() };
    let end = end.copied().filter(|_| keys.held.again().is_none());
    let next = if up != down && in_grid.contains(selected) {
        closest_in_line().or(end)
    } else if up != down {
        let index = all.iter().position(|button| *button == selected);
        let next = index.and_then(|index| match down {
            true => all.get(index + 1),
            false => all.get(index.checked_sub(1)?),
        });
        next.copied().or(end)
    } else if left != right && !uses_left_right.contains(selected) {
        // to the next column, if there is one
        let distance = |button: &Entity| {
            let [from, to] = buttons.get_many([selected, *button]).ok()?;
            let offset = to.translation - from.translation;
            let ahead = if right { offset.x } else { -offset.x };
            (offset.y.abs() < 1. && ahead > 0.).then_some((*button, ahead))
        };
        all.iter()
            .filter_map(distance)
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
            .map(|(button, _)| button)
    } else {
        None
    };
    if let Some(next) = next.filter(|next| *next != selected) {
        focus.set(next, FocusCause::Navigated);
        sfx.write(Sfx::Move);
    }
}

fn go_back(
    mut commands: Commands,
    keys: MenuKeys,
    buttons: Query<Entity, (With<Button>, With<GoesBack>)>,
) {
    if let (true, Some(back)) = (keys.pressed(GamepadButton::East), buttons.iter().next()) {
        commands.trigger(Activate { entity: back });
    }
}

fn mark_selected(
    mut commands: Commands,
    focus: Res<InputFocus>,
    images: Option<Res<EggImages>>,
    mut buttons: Query<(Entity, &mut BackgroundColor), (With<Button>, Without<UsesLeftRight>)>,
    eggs: Query<Entity, With<SideEgg>>,
) {
    // there are no buttons before the eggs have loaded
    let Some(images) = images else { return };
    // another skin is another egg
    if !focus.is_changed() && !images.is_changed() {
        return;
    }

    for egg in &eggs {
        commands.entity(egg).despawn();
    }

    for (button, mut color) in &mut buttons {
        if focus.get() != Some(button) {
            color.set_if_neq(BackgroundColor(NORMAL_BUTTON));
            continue;
        }

        color.set_if_neq(BackgroundColor(SELECTED_BUTTON));
        commands.entity(button).with_children(|parent| {
            for side in [-1., 1.] {
                parent.spawn((
                    SideEgg(side),
                    ImageNode::new(images.egg.clone()),
                    Pickable::IGNORE,
                    egg_node(side, 0., 0.),
                ));
            }
        });
    }
}

/// Just outside the button, halfway down.
fn egg_node(side: f32, size: f32, gap: f32) -> Node {
    let mut node = Node {
        display: match size < SMALLEST_EGG {
            true => Display::None,
            false => Display::Flex,
        },
        position_type: PositionType::Absolute,
        top: Val::Percent(50.),
        margin: UiRect {
            top: Val::Px(-size / 2.),
            ..UiRect::horizontal(Val::Px(gap))
        },
        width: Val::Px(size),
        height: Val::Px(size),
        ..default()
    };
    if side < 0. {
        node.right = Val::Percent(100.);
    } else {
        node.left = Val::Percent(100.);
    }
    node
}

type Places<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static ComputedNode,
        &'static UiGlobalTransform,
        Option<&'static SlideIn>,
    ),
    With<Button>,
>;

fn place_eggs(
    time: Res<Time>,
    layout: Res<Layout>,
    buttons: Places,
    mut eggs: Query<(&ChildOf, &SideEgg, &mut Node, &mut UiTransform)>,
) {
    const ROOM: f32 = EGG_SIZE + EGG_GAP + EGG_BOB;
    for (child_of, SideEgg(side), mut node, mut transform) in &mut eggs {
        let room = room_beside(child_of.parent(), &layout, &buttons);
        // where it's tight they are smaller, and closer to the button
        let size = EGG_SIZE.min(0.62 * room);
        let looseness = ((room - size) / (ROOM - EGG_SIZE)).min(1.);
        node.set_if_neq(egg_node(*side, size, looseness * EGG_GAP));

        let offset = looseness * EGG_BOB * f32::sin(time.elapsed_secs() * 4.);
        transform.translation = Val2::px(side * offset, 0.);
    }
}

/// From a button to the edge of the screen or the next column, on the side where that is closer.
fn room_beside(button: Entity, layout: &Layout, buttons: &Places) -> f32 {
    let place = |node: &ComputedNode, transform: &UiGlobalTransform, slide: Option<&SlideIn>| {
        let scale = node.inverse_scale_factor();
        // a button that's still sliding in has the room that it's going to have
        let offset = Vec2::new(slide.map_or(0., SlideIn::offset), 0.);
        Rect::from_center_size(transform.translation * scale - offset, node.size() * scale)
    };
    let Ok((_, node, transform, slide)) = buttons.get(button) else {
        return 0.;
    };
    let own = place(node, transform, slide);

    buttons
        .iter()
        .filter(|(entity, ..)| *entity != button)
        .map(|(_, node, transform, slide)| place(node, transform, slide))
        .flat_map(|other| [own.min.x - other.max.x, other.min.x - own.max.x])
        .filter(|gap| *gap > 0.)
        .chain([own.min.x, layout.ui_size.x - own.max.x])
        .fold(f32::INFINITY, f32::min)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_buttons_fit_beside_each_other_on_a_phone_on_its_side() {
        let sideways = Layout {
            portrait: false,
            ui_size: Vec2::new(900., 500.),
        };
        let widest = button_size(Vec2::new(620., 48.), &sideways);
        assert!(2. * widest.x + 16. < sideways.ui_size.x);
        assert_eq!(widest.y, 62.);

        let monitor = Layout::default();
        assert_eq!(button_size(BUTTON_SIZE, &monitor), BUTTON_SIZE);
    }
}
