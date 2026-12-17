//! Making a skin: a colour for egg 1, one for egg 9, and a pattern. The player wears it meanwhile,
//! so the big eggs and everything behind them show what it's like.

use bevy::{
    input_focus::{AutoFocus, InputFocus},
    picking::events::{PointerDragEnter, PointerPress},
    prelude::*,
    settings::{SaveSettingsDeferred, SaveSettingsSync},
    ui_widgets::Activate,
};
use rand::RngExt;

use crate::{
    background::PANEL_COLOR,
    button::{
        button, spawn_button, MenuKeys, UsesLeftRight, BUTTON_SIZE, COMPACT_BUTTON_SIZE,
        NORMAL_BUTTON,
    },
    despawn_screen,
    eggs::{EggImages, NUMBERS},
    layout::{Arranged, Layout},
    sfx::Sfx,
    skin_choice::{SkinChoice, OWN},
    skins::own::{EggColor, OwnSkin, Pattern, HUES, TONE_COUNT},
};

use super::{
    skins::{
        background, column, egg_node, spawn_chosen_eggs, width_for_the_rest, CHOSEN_COLOR, GAP,
    },
    MenuButtonAction, MenuState,
};

pub fn own_skin_plugin(app: &mut App) {
    app.add_systems(OnEnter(MenuState::OwnSkin), (put_on, setup).chain())
        .add_systems(
            OnExit(MenuState::OwnSkin),
            despawn_screen::<OnOwnSkinScreen>,
        )
        .add_systems(
            Update,
            (change_with_keys, show_own, mark_selected)
                .chain()
                .run_if(in_state(MenuState::OwnSkin)),
        )
        .add_observer(press_swatch)
        .add_observer(drag_over_swatch)
        .add_observer(surprise);
}

#[derive(Component)]
struct OnOwnSkinScreen;

#[derive(Component)]
struct SurpriseButton;

/// A row of things to choose from. It's a button, which left and right change.
#[derive(Component, Clone, Copy)]
#[require(UsesLeftRight)]
enum Strip {
    Hue(End),
    Tone(End),
    Pattern,
}

#[derive(Clone, Copy)]
enum End {
    First,
    Last,
}

/// One of the things in a strip.
#[derive(Component)]
struct Swatch(usize);

impl End {
    fn color(self, own: &OwnSkin) -> EggColor {
        match self {
            End::First => own.first,
            End::Last => own.last,
        }
    }

    fn color_mut(self, own: &mut OwnSkin) -> &mut EggColor {
        match self {
            End::First => &mut own.first,
            End::Last => &mut own.last,
        }
    }
}

impl Strip {
    fn count(self) -> usize {
        match self {
            Strip::Hue(_) => HUES,
            Strip::Tone(_) => TONE_COUNT,
            Strip::Pattern => Pattern::ALL.len(),
        }
    }

    fn chosen(self, own: &OwnSkin) -> usize {
        let index = match self {
            Strip::Hue(end) => end.color(own).hue as usize,
            Strip::Tone(end) => end.color(own).tone as usize,
            Strip::Pattern => Pattern::ALL
                .iter()
                .position(|pattern| *pattern == own.pattern)
                .unwrap_or(0),
        };
        index.min(self.count() - 1)
    }

    fn choose(self, own: &mut OwnSkin, index: usize) {
        match self {
            Strip::Hue(end) => end.color_mut(own).hue = index as u8,
            Strip::Tone(end) => end.color_mut(own).tone = index as u8,
            Strip::Pattern => own.pattern = Pattern::ALL[index],
        }
    }

    /// What choosing it would give, so the hues come in the chosen tone and the other way around.
    fn swatch_color(self, own: &OwnSkin, index: usize) -> Color {
        let color = match self {
            Strip::Hue(end) => EggColor {
                hue: index as u8,
                ..end.color(own)
            },
            Strip::Tone(end) => EggColor {
                tone: index as u8,
                ..end.color(own)
            },
            Strip::Pattern => return NORMAL_BUTTON,
        };
        color.color().into()
    }
}

/// Also when the screen is opened with its address.
fn put_on(mut commands: Commands, mut choice: ResMut<SkinChoice>) {
    if choice.id != OWN {
        choice.id = OWN.to_string();
        commands.queue(SaveSettingsSync::IfChanged);
    }
}

const STRIP_HEIGHT: f32 = 46.;
const STRIP_BORDER: f32 = 4.;
/// Beside the two strips for its colour.
const EGG_SIZE: f32 = 2. * STRIP_HEIGHT;

fn setup(mut commands: Commands, eggs: Res<EggImages>, choice: Res<SkinChoice>) {
    commands
        .spawn((OnOwnSkinScreen, Arranged::new(background)))
        .with_children(|screen| {
            screen.spawn(Arranged::new(column)).with_children(|top| {
                let back = (MenuButtonAction::Skins, AutoFocus);
                spawn_button(top, back, BUTTON_SIZE, "Back To Skins");
                spawn_chosen_eggs(top, &eggs, &choice);
            });
            screen
                .spawn((
                    BackgroundColor(PANEL_COLOR),
                    Arranged::new(|layout| Node {
                        padding: UiRect::all(Val::Px(GAP)),
                        row_gap: Val::Px(GAP),
                        width: Val::Px(width_for_the_rest(layout, 680.)),
                        ..column(layout)
                    }),
                ))
                .with_children(|panel| {
                    for (end, number) in [(End::First, 1), (End::Last, NUMBERS)] {
                        panel
                            .spawn(Node {
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(GAP),
                                width: Val::Percent(100.),
                                ..default()
                            })
                            .with_children(|line| {
                                line.spawn((eggs.image_node(number), egg_node(EGG_SIZE)));
                                line.spawn(Node {
                                    flex_direction: FlexDirection::Column,
                                    row_gap: Val::Px(4.),
                                    flex_grow: 1.,
                                    ..default()
                                })
                                .with_children(|strips| {
                                    spawn_strip(strips, Strip::Hue(end));
                                    spawn_strip(strips, Strip::Tone(end));
                                });
                            });
                    }
                    spawn_strip(panel, Strip::Pattern);
                    spawn_button(panel, SurpriseButton, COMPACT_BUTTON_SIZE, "Surprise me");
                });
        });
}

fn spawn_strip(parent: &mut ChildSpawnerCommands<'_>, strip: Strip) {
    parent
        .spawn((strip, button(move |layout| strip_node(layout, strip))))
        .with_children(|swatches| {
            for index in 0..strip.count() {
                // show_own fills in the colours
                let mut swatch = swatches.spawn((
                    Swatch(index),
                    BackgroundColor::default(),
                    BorderColor::default(),
                    Node {
                        height: Val::Px(STRIP_HEIGHT - 2. * STRIP_BORDER),
                        border: UiRect::all(Val::Px(4.)),
                        border_radius: BorderRadius::all(Val::Px(8.)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                ));
                if let Strip::Pattern = strip {
                    swatch.with_child((
                        Text::new(format!("{:?}", Pattern::ALL[index])),
                        TextFont::from_font_size(18.),
                        Pickable::IGNORE,
                    ));
                }
            }
        });
}

fn strip_node(layout: &Layout, strip: Strip) -> Node {
    // upright, a phone is too narrow for a finger to hit one of so many
    let rows = match strip {
        Strip::Hue(_) if layout.portrait && layout.is_phone() => 2,
        _ => 1,
    };
    Node {
        display: Display::Grid,
        grid_template_columns: RepeatedGridTrack::flex((strip.count() / rows) as u16, 1.),
        width: Val::Percent(100.),
        border: UiRect::all(Val::Px(STRIP_BORDER)),
        border_radius: BorderRadius::all(Val::Px(10.)),
        ..default()
    }
}

fn show_own(
    choice: Res<SkinChoice>,
    strips: Query<(&Strip, &Children)>,
    mut swatches: Query<(&Swatch, &mut BackgroundColor, &mut BorderColor)>,
    new: Query<(), Added<Swatch>>,
) {
    if !choice.is_changed() && new.is_empty() {
        return;
    }
    for (strip, children) in &strips {
        let chosen = strip.chosen(&choice.own);
        let mut swatches = swatches.iter_many_mut(children);
        while let Some(Ok((Swatch(index), mut color, mut border))) = swatches.fetch_next() {
            color.set_if_neq(BackgroundColor(strip.swatch_color(&choice.own, *index)));
            border.set_if_neq(BorderColor::all(match *index == chosen {
                true => CHOSEN_COLOR,
                false => NORMAL_BUTTON,
            }));
        }
    }
}

fn mark_selected(
    focus: Res<InputFocus>,
    mut strips: Query<(Entity, &mut BorderColor), With<Strip>>,
) {
    if !focus.is_changed() {
        return;
    }
    for (strip, mut border) in &mut strips {
        border.set_if_neq(BorderColor::all(match focus.get() == Some(strip) {
            true => Color::WHITE,
            false => Color::BLACK,
        }));
    }
}

/// What every way to change the skin goes through.
fn change(choice: &mut ResMut<SkinChoice>, commands: &mut Commands, own: OwnSkin) -> bool {
    if choice.own == own {
        return false;
    }
    choice.own = own;
    // once, after a drag over many colours
    commands.queue(SaveSettingsDeferred::default());
    true
}

fn press_swatch(
    press: On<PointerPress>,
    swatches: Query<(&Swatch, &ChildOf)>,
    strips: Query<&Strip>,
    mut choice: ResMut<SkinChoice>,
    mut commands: Commands,
) {
    let Ok((Swatch(index), strip)) = swatches.get(press.entity) else {
        return;
    };
    if let Ok(strip) = strips.get(strip.parent()) {
        let mut own = choice.own;
        strip.choose(&mut own, *index);
        change(&mut choice, &mut commands, own);
    }
}

/// Sliding along a strip, but not on to another one.
fn drag_over_swatch(
    drag: On<PointerDragEnter>,
    swatches: Query<(&Swatch, &ChildOf)>,
    strips: Query<&Strip>,
    mut choice: ResMut<SkinChoice>,
    mut commands: Commands,
    mut sfx: MessageWriter<Sfx>,
) {
    let Ok([(Swatch(index), strip), (_, from)]) = swatches.get_many([drag.entity, drag.dragged])
    else {
        return;
    };
    if strip.parent() != from.parent() {
        return;
    }
    if let Ok(strip) = strips.get(strip.parent()) {
        let mut own = choice.own;
        strip.choose(&mut own, *index);
        if change(&mut choice, &mut commands, own) {
            sfx.write(Sfx::Move);
        }
    }
}

fn change_with_keys(
    keys: MenuKeys,
    focus: Res<InputFocus>,
    strips: Query<&Strip>,
    mut choice: ResMut<SkinChoice>,
    mut commands: Commands,
    mut sfx: MessageWriter<Sfx>,
) {
    let (left, right) = (keys.left(), keys.right());
    if left == right {
        return;
    }
    if let Some(strip) = focus.get().and_then(|button| strips.get(button).ok()) {
        let step = if right { 1 } else { strip.count() - 1 };
        let mut own = choice.own;
        strip.choose(&mut own, (strip.chosen(&choice.own) + step) % strip.count());
        change(&mut choice, &mut commands, own);
        sfx.write(Sfx::Move);
    }
}

fn surprise(
    activate: On<Activate>,
    button: Query<(), With<SurpriseButton>>,
    mut choice: ResMut<SkinChoice>,
    mut commands: Commands,
) {
    if !button.contains(activate.entity) {
        return;
    }
    let mut rng = rand::rng();
    let mut own = choice.own;
    for strip in [
        Strip::Hue(End::First),
        Strip::Tone(End::First),
        Strip::Hue(End::Last),
        Strip::Tone(End::Last),
        Strip::Pattern,
    ] {
        strip.choose(&mut own, rng.random_range(0..strip.count()));
    }
    change(&mut choice, &mut commands, own);
}
