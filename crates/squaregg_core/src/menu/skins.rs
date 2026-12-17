//! Choosing what the eggs look like. The big eggs show the skin that is on, and so do all of the
//! others in the game: choosing one puts it on at once.

use std::collections::HashMap;

use bevy::{
    input::mouse::MouseWheel, input_focus::AutoFocus, platform::time::Instant, prelude::*,
    settings::SaveSettingsSync, ui_widgets::Activate,
};

use crate::{
    background::PANEL_COLOR,
    button::{button, spawn_button, BUTTON_SIZE},
    eggs::{sample_image, Egg, EggImages, EggSource, NUMBERS, PAINT_TIME, SAMPLE, SAMPLE_ASPECT},
    layout::{Arranged, Layout},
    skin_choice::{Look, SkinChoice},
    skins::SKINS,
};

use super::{MenuButtonAction, MenuState};

pub fn skins_plugin(app: &mut App) {
    app.add_systems(OnEnter(MenuState::Skins), open)
        .add_systems(
            OnExit(MenuState::Skins),
            crate::despawn_screen::<OnSkinsScreen>,
        )
        .add_systems(
            Update,
            (
                paint_samples.run_if(any_with_component::<Sample>),
                show_choice.run_if(resource_changed::<SkinChoice>),
                turn_with_wheel.run_if(in_state(MenuState::Skins)),
            ),
        )
        .add_observer(choose)
        .add_observer(turn_page);
}

#[derive(Component)]
struct OnSkinsScreen;

/// Puts the skin on.
#[derive(Component)]
struct SkinCard(Look);

/// Will show a few eggs of the skin.
#[derive(Component)]
struct Sample(Look);

#[derive(Component)]
struct ChosenName;

/// Shows another page with skins, counted from 0.
#[derive(Component)]
struct TurnTo(usize);

/// So many fit on every screen.
const CARDS: usize = 14;
const OWN_LABEL: &str = "Make your own";

/// The one that is on.
pub const CHOSEN_COLOR: Color = Color::srgb(1., 0.8, 0.25);
pub const GAP: f32 = 10.;
const CARD_GAP: f32 = 8.;
const CARD_BORDER: f32 = 5.;
const LABEL_SIZE: f32 = 16.;

/// Next to the button for an own skin, and the one for the other pages if there are any.
fn skins_per_page(skins: usize) -> usize {
    match skins < CARDS {
        true => CARDS - 1,
        false => CARDS - 2,
    }
}

fn open(mut commands: Commands, choice: Res<SkinChoice>) {
    let id = choice.look().id();
    let chosen = SKINS.iter().position(|skin| skin.id == id);
    let page = chosen.unwrap_or(0) / skins_per_page(SKINS.len());
    commands.run_system_cached_with(show_page, page);
}

fn show_page(
    In(page): In<usize>,
    mut commands: Commands,
    eggs: Res<EggImages>,
    choice: Res<SkinChoice>,
    before: Query<Entity, With<OnSkinsScreen>>,
) {
    let turned = !before.is_empty();
    for screen in &before {
        commands.entity(screen).despawn();
    }

    let per_page = skins_per_page(SKINS.len());
    let pages = SKINS.len().div_ceil(per_page);
    let skins: Vec<_> = SKINS.iter().skip(page * per_page).take(per_page).collect();
    // on the last page the buttons stay where they were
    let cards = if pages > 1 { CARDS } else { skins.len() + 1 };
    let empty = cards - 1 - (pages > 1) as usize - skins.len();

    commands
        .spawn((OnSkinsScreen, Arranged::new(background)))
        .with_children(|screen| {
            screen.spawn(Arranged::new(column)).with_children(|top| {
                let back = MenuButtonAction::MainMenu;
                match turned {
                    true => spawn_button(top, back, BUTTON_SIZE, "Back To Menu"),
                    false => spawn_button(top, (back, AutoFocus), BUTTON_SIZE, "Back To Menu"),
                }
                spawn_chosen_eggs(top, &eggs, &choice);
            });
            screen
                .spawn(Arranged::new(move |layout| card_grid(layout, cards)))
                .with_children(|grid| {
                    for skin in skins {
                        let look = Look::BuiltIn(skin);
                        spawn_card(grid, SkinCard(look), look, skin.name, &choice);
                    }
                    for _ in 0..empty {
                        grid.spawn(Arranged::new(card_node));
                    }
                    if pages > 1 {
                        let to = (page + 1) % pages;
                        let mut more = grid.spawn((TurnTo(to), button(card_node)));
                        let text = format!("More ({}/{pages})", page + 1);
                        more.with_child((Text::new(text), label_font()));
                        if turned {
                            more.insert(AutoFocus);
                        }
                    }
                    let own = Look::Own(choice.own);
                    let action = (SkinCard(own), MenuButtonAction::OwnSkin);
                    spawn_card(grid, action, own, OWN_LABEL, &choice);
                });
        });
}

/// The eggs from 1 to 9 as they are on the board, with the name of the skin.
pub fn spawn_chosen_eggs(
    parent: &mut ChildSpawnerCommands<'_>,
    eggs: &EggImages,
    choice: &SkinChoice,
) {
    parent
        .spawn((
            BackgroundColor(PANEL_COLOR),
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(4.),
                padding: UiRect::all(Val::Px(10.)),
                ..default()
            },
        ))
        .with_children(|panel| {
            panel.spawn((
                ChosenName,
                Text::new(choice.look().name()),
                TextFont::from_font_size(20.),
            ));
            panel
                .spawn(Arranged::new(|layout| {
                    let (size, in_a_row) = big_eggs(layout);
                    Node {
                        flex_wrap: FlexWrap::Wrap,
                        justify_content: JustifyContent::Center,
                        width: Val::Px(in_a_row as f32 * size * EGG_WIDTH + 1.),
                        ..default()
                    }
                }))
                .with_children(|row| {
                    for number in 1..=NUMBERS {
                        row.spawn((
                            eggs.image_node(number),
                            Arranged::new(|layout| egg_node(big_eggs(layout).0)),
                        ));
                    }
                });
        });
}

/// An egg is narrower than its picture.
const EGG_WIDTH: f32 = 0.8;

/// `size` is how high it is. The empty sides of its picture stick out.
pub fn egg_node(size: f32) -> Node {
    Node {
        width: Val::Px(size),
        height: Val::Px(size),
        margin: UiRect::horizontal(Val::Px((EGG_WIDTH - 1.) / 2. * size)),
        flex_shrink: 0.,
        ..default()
    }
}

/// Their size, and how many there are beside each other.
fn big_eggs(layout: &Layout) -> (f32, usize) {
    if layout.is_low() {
        return (96., 3);
    }
    if layout.is_phone() {
        // what the cards leave
        return (((layout.ui_size.y - 656.) / 2.).clamp(60., 84.), 5);
    }
    let room = (layout.ui_size.x - 80.) / NUMBERS as f32 / EGG_WIDTH;
    let size = room.min(0.15 * layout.ui_size.y).min(170.);
    (size, NUMBERS as usize)
}

/// On a phone on its side, the big eggs are beside everything else.
pub fn background(layout: &Layout) -> Node {
    Node {
        flex_direction: match layout.is_low() {
            true => FlexDirection::Row,
            false => FlexDirection::Column,
        },
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        row_gap: Val::Px(if layout.is_phone() { GAP } else { 20. }),
        column_gap: Val::Px(20.),
        height: Val::Vh(100.),
        width: Val::Vw(100.),
        ..default()
    }
}

pub fn column(layout: &Layout) -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: Val::Px(if layout.is_phone() { GAP } else { 20. }),
        ..default()
    }
}

/// How much is left beside the big eggs on a phone on its side, or else below them.
pub fn width_for_the_rest(layout: &Layout, most: f32) -> f32 {
    let room = match layout.is_low() {
        true => layout.ui_size.x - 320.,
        false => layout.ui_size.x - 40.,
    };
    room.min(most)
}

fn card_columns(layout: &Layout) -> usize {
    match (layout.is_low(), layout.portrait) {
        (true, _) => 3,
        (false, true) if layout.is_phone() => 2,
        (false, true) => 3,
        (false, false) => 5,
    }
}

fn card_grid(layout: &Layout, cards: usize) -> Node {
    let columns = card_columns(layout);
    Node {
        display: Display::Grid,
        // the next column goes on where the one before ends, like the arrow keys do
        grid_auto_flow: GridAutoFlow::Column,
        grid_template_rows: RepeatedGridTrack::auto(cards.div_ceil(columns) as u16),
        row_gap: Val::Px(CARD_GAP),
        column_gap: Val::Px(GAP),
        ..default()
    }
}

fn card_width(layout: &Layout) -> f32 {
    let columns = card_columns(layout) as f32;
    let room = width_for_the_rest(layout, 1180.);
    ((room - (columns - 1.) * GAP) / columns).floor()
}

fn sample_node(layout: &Layout) -> Node {
    let widest = card_width(layout) - 2. * CARD_BORDER - 6.;
    let highest = match layout.is_phone() {
        true if layout.portrait && layout.ui_size.y < 900. => 38.,
        true => 44.,
        false => 54.,
    };
    let height = (widest / SAMPLE_ASPECT).min(highest);
    Node {
        width: Val::Px(height * SAMPLE_ASPECT),
        height: Val::Px(height),
        ..default()
    }
}

fn card_node(layout: &Layout) -> Node {
    let Val::Px(sample) = sample_node(layout).height else {
        unreachable!("it's in pixels")
    };
    Node {
        width: Val::Px(card_width(layout)),
        // a long name takes two lines
        min_height: Val::Px(sample + 1.2 * LABEL_SIZE + 2. * CARD_BORDER + 2.),
        border: UiRect::all(Val::Px(CARD_BORDER)),
        flex_direction: FlexDirection::Column,
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        border_radius: BorderRadius::all(Val::Px(10.)),
        ..default()
    }
}

fn label_font() -> TextFont {
    TextFont::from_font_size(LABEL_SIZE)
}

fn spawn_card(
    grid: &mut ChildSpawnerCommands<'_>,
    action: impl Bundle,
    look: Look,
    label: &str,
    choice: &SkinChoice,
) {
    grid.spawn((action, button(card_node)))
        .insert(border(look, choice))
        .with_children(|card| {
            card.spawn((
                Sample(look),
                ImageNode::default(),
                Arranged::new(sample_node),
            ));
            card.spawn((
                Text::new(label),
                label_font(),
                TextLayout::justify(Justify::Center),
            ));
        });
}

fn border(look: Look, choice: &SkinChoice) -> BorderColor {
    BorderColor::all(match look.id() == choice.look().id() {
        true => CHOSEN_COLOR,
        false => Color::BLACK,
    })
}

/// A few eggs in every frame, so that the screen is there at once. The samples are kept for the next
/// time.
fn paint_samples(
    mut commands: Commands,
    source: Res<EggSource>,
    mut kept: Local<HashMap<&'static str, Handle<Image>>>,
    mut unfinished: Local<Option<(Entity, Vec<Egg>)>>,
    mut images: ResMut<Assets<Image>>,
    mut samples: Query<(Entity, &Sample, &mut ImageNode)>,
) {
    let start = Instant::now();
    for (entity, Sample(look), mut node) in &mut samples {
        // the player's own one can look different every time
        let sample = kept.get(look.id());
        let sample = sample.filter(|_| !matches!(look, Look::Own(_)));
        node.image = match sample {
            Some(sample) => sample.clone(),
            None => {
                let mut eggs = match unfinished.take() {
                    Some((of, eggs)) if of == entity => eggs,
                    _ => Vec::new(),
                };
                while eggs.len() < SAMPLE.len() {
                    if start.elapsed() > PAINT_TIME {
                        *unfinished = Some((entity, eggs));
                        return;
                    }
                    eggs.push(source.paint_for_sample(*look, SAMPLE[eggs.len()]));
                }
                images.add(sample_image(&eggs))
            }
        };
        kept.insert(look.id(), node.image.clone());
        commands.entity(entity).remove::<Sample>();
    }
}

fn show_choice(
    choice: Res<SkinChoice>,
    mut cards: Query<(&SkinCard, &mut BorderColor)>,
    mut name: Query<&mut Text, With<ChosenName>>,
) {
    for (SkinCard(look), mut color) in &mut cards {
        color.set_if_neq(border(*look, &choice));
    }
    for mut name in &mut name {
        name.set_if_neq(Text::new(choice.look().name()));
    }
}

fn choose(
    activate: On<Activate>,
    cards: Query<&SkinCard>,
    mut choice: ResMut<SkinChoice>,
    mut commands: Commands,
) {
    let Ok(SkinCard(look)) = cards.get(activate.entity) else {
        return;
    };
    if choice.id != look.id() {
        choice.id = look.id().to_string();
        commands.queue(SaveSettingsSync::IfChanged);
    }
}

fn turn_page(activate: On<Activate>, buttons: Query<&TurnTo>, mut commands: Commands) {
    if let Ok(TurnTo(page)) = buttons.get(activate.entity) {
        commands.run_system_cached_with(show_page, *page);
    }
}

fn turn_with_wheel(
    mut commands: Commands,
    time: Res<Time>,
    mut wheel: MessageReader<MouseWheel>,
    next: Query<&TurnTo>,
    mut turned_at: Local<f32>,
) {
    const PAUSE: f32 = 0.4;
    let turned: f32 = wheel.read().map(|wheel| wheel.y).sum();
    let Some(TurnTo(next)) = next.iter().next() else {
        return;
    };
    // a touchpad goes on for a while
    if turned == 0. || time.elapsed_secs() - *turned_at < PAUSE {
        return;
    }
    *turned_at = time.elapsed_secs();
    let pages = SKINS.len().div_ceil(skins_per_page(SKINS.len()));
    let page = match turned < 0. {
        true => *next,
        false => (*next + pages - 2) % pages,
    };
    commands.run_system_cached_with(show_page, page);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_skin_is_on_a_page() {
        for skins in 1..60 {
            let per_page = skins_per_page(skins);
            let pages = skins.div_ceil(per_page);
            let cards = per_page.min(skins) + 1 + (pages > 1) as usize;
            assert!(cards <= CARDS && pages * per_page >= skins);
        }
    }
}
