//! Choosing what the game shows. Every button says what it's like now, and pressing it changes that.

use bevy::{input_focus::AutoFocus, prelude::*, settings::SaveSettingsSync, ui_widgets::Activate};

use crate::{
    appearance::{Appearance, WrongSums},
    background::PANEL_COLOR,
    button::{spawn_button, BUTTON_SIZE},
    layout::{Arranged, Layout},
};

use super::{MenuButtonAction, MenuState};

pub fn appearance_plugin(app: &mut App) {
    app.add_systems(OnEnter(MenuState::Appearance), setup)
        .add_systems(Update, show_choices.run_if(in_state(MenuState::Appearance)))
        .add_observer(change);
}

#[derive(Component, Clone, Copy, PartialEq, Debug)]
enum Choice {
    AreaText,
    ComboText,
    WrongSums,
    Go,
    LastArea,
    Hints,
    Stats,
    MapNumber,
    Background,
}

impl Choice {
    const ALL: [Choice; 9] = [
        Choice::AreaText,
        Choice::ComboText,
        Choice::WrongSums,
        Choice::Go,
        Choice::LastArea,
        Choice::Hints,
        Choice::Stats,
        Choice::MapNumber,
        Choice::Background,
    ];

    fn label(self) -> &'static str {
        match self {
            Choice::AreaText => "Area points",
            Choice::ComboText => "Combo points",
            Choice::WrongSums => "Wrong sums",
            Choice::Go => "At the start",
            Choice::LastArea => "Last area",
            Choice::Hints => "Hints",
            Choice::Stats => "Stats beside the board",
            Choice::MapNumber => "Map number",
            Choice::Background => "Eggs behind the menu",
        }
    }

    /// For words it's an example of them.
    fn value(self, appearance: &Appearance) -> &'static str {
        let (is_on, on) = match self {
            Choice::AreaText => (appearance.area_text, "AREA +6"),
            Choice::ComboText => (appearance.combo_text, "3 COMBO +5"),
            Choice::WrongSums => match appearance.wrong_sums {
                WrongSums::Compared => (true, "7 < 10"),
                WrongSums::Sum => (true, "7"),
                WrongSums::Nothing => (false, ""),
            },
            Choice::Go => (appearance.go, "GO!"),
            Choice::LastArea => (appearance.last_area, "yellow"),
            Choice::Hints => (appearance.hints, "shaking eggs"),
            Choice::Stats => (appearance.stats, "on"),
            Choice::MapNumber => (appearance.map_number, "on"),
            Choice::Background => (appearance.background, "on"),
        };
        if is_on {
            on
        } else {
            "off"
        }
    }

    fn change(self, appearance: &mut Appearance) {
        let on = match self {
            Choice::WrongSums => {
                appearance.wrong_sums = match appearance.wrong_sums {
                    WrongSums::Compared => WrongSums::Sum,
                    WrongSums::Sum => WrongSums::Nothing,
                    WrongSums::Nothing => WrongSums::Compared,
                };
                return;
            }
            Choice::AreaText => &mut appearance.area_text,
            Choice::ComboText => &mut appearance.combo_text,
            Choice::Go => &mut appearance.go,
            Choice::LastArea => &mut appearance.last_area,
            Choice::Hints => &mut appearance.hints,
            Choice::Stats => &mut appearance.stats,
            Choice::MapNumber => &mut appearance.map_number,
            Choice::Background => &mut appearance.background,
        };
        *on = !*on;
    }
}

const ROW_SIZE: Vec2 = Vec2::new(420., 48.);
const GAP: f32 = 10.;

fn setup(mut commands: Commands) {
    commands
        .spawn((
            DespawnOnExit(MenuState::Appearance),
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(GAP),
                height: Val::Percent(100.),
                width: Val::Percent(100.),
                ..default()
            },
        ))
        .with_children(|parent| {
            let back = (MenuButtonAction::Settings, AutoFocus);
            spawn_button(parent, back, BUTTON_SIZE, "Back To Settings");
            parent.spawn((
                Text::new("What do you want to see?"),
                BackgroundColor(PANEL_COLOR),
                Node {
                    padding: UiRect::axes(Val::Px(20.), Val::Px(10.)),
                    ..default()
                },
            ));
            parent
                .spawn(Arranged::new(list_node))
                .with_children(|list| {
                    for choice in Choice::ALL {
                        // show_choices fills in the text
                        spawn_button(list, choice, ROW_SIZE, "");
                    }
                });
        });
}

/// In two columns wherever there is room for them, as there are many.
fn list_node(layout: &Layout) -> Node {
    let columns = if layout.portrait { 1 } else { 2 };
    Node {
        display: Display::Grid,
        // the second column goes on where the first one ends, like the arrow keys do
        grid_auto_flow: GridAutoFlow::Column,
        grid_template_rows: RepeatedGridTrack::auto(Choice::ALL.len().div_ceil(columns) as u16),
        row_gap: Val::Px(GAP),
        column_gap: Val::Px(16.),
        ..default()
    }
}

fn show_choices(
    appearance: Res<Appearance>,
    rows: Query<(&Choice, &Children)>,
    mut texts: Query<&mut Text>,
) {
    for (choice, children) in &rows {
        let mut texts = texts.iter_many_mut(children);
        if let Some(Ok(mut text)) = texts.fetch_next() {
            let value = choice.value(&appearance);
            text.set_if_neq(Text(format!("{}: {value}", choice.label())));
        }
    }
}

fn change(
    activate: On<Activate>,
    rows: Query<&Choice>,
    mut appearance: ResMut<Appearance>,
    mut commands: Commands,
) {
    if let Ok(choice) = rows.get(activate.entity) {
        choice.change(&mut appearance);
        commands.queue(SaveSettingsSync::IfChanged);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn at_first_everything_is_there() {
        let appearance = Appearance::default();
        for choice in Choice::ALL {
            assert_ne!(choice.value(&appearance), "off");
        }
    }

    #[test]
    fn every_choice_can_be_turned_off_and_on_again() {
        for choice in Choice::ALL {
            let mut appearance = Appearance::default();
            let mut values = vec![choice.value(&appearance)];
            loop {
                choice.change(&mut appearance);
                if appearance == Appearance::default() {
                    break;
                }
                values.push(choice.value(&appearance));
                // and nothing else
                for other in Choice::ALL.into_iter().filter(|other| *other != choice) {
                    let before = other.value(&Appearance::default());
                    assert_eq!(other.value(&appearance), before);
                }
            }
            assert_eq!(values.last(), Some(&"off"));
            let values_of_it = if choice == Choice::WrongSums { 3 } else { 2 };
            assert_eq!(values.len(), values_of_it);
        }
    }
}
