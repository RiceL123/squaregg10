#[cfg(target_arch = "wasm32")]
use bevy::{input_focus::tab_navigation::TabIndex, picking::hover::Hovered, ui_widgets::Button};
use bevy::{input_focus::AutoFocus, prelude::*};

use crate::{
    background::PANEL_COLOR,
    button::{spawn_button, BUTTON_SIZE, NORMAL_BUTTON},
    despawn_screen,
    layout::{Arranged, Layout},
};

use super::{MenuButtonAction, MenuState};

pub fn about_plugin(app: &mut App) {
    app.add_systems(OnEnter(MenuState::About), about_setup)
        .add_systems(
            OnExit(MenuState::About),
            despawn_screen::<OnAboutMenuScreen>,
        );
}

#[derive(Component)]
struct OnAboutMenuScreen;

struct Project {
    name: &'static str,
    role: &'static str,
    licence: &'static str,
    #[cfg_attr(not(target_arch = "wasm32"), expect(dead_code))]
    page: &'static str,
}

const PROJECTS: [Project; 12] = [
    Project {
        name: "Bevy",
        role: "the game engine",
        licence: "MIT or Apache-2.0",
        page: "https://bevy.org",
    },
    Project {
        name: "Rust",
        role: "the language of the game",
        licence: "MIT or Apache-2.0",
        page: "https://rust-lang.org",
    },
    Project {
        name: "wgpu",
        role: "drawing with WebGL",
        licence: "MIT or Apache-2.0",
        page: "https://wgpu.rs",
    },
    Project {
        name: "wasm-bindgen",
        role: "getting the game into the browser",
        licence: "MIT or Apache-2.0",
        page: "https://wasm-bindgen.github.io/wasm-bindgen/",
    },
    Project {
        name: "Binaryen",
        role: "making the download smaller",
        licence: "Apache-2.0",
        page: "https://github.com/WebAssembly/binaryen",
    },
    Project {
        name: "Swash",
        role: "the numbers on the eggs",
        licence: "MIT or Apache-2.0",
        page: "https://github.com/dfrg/swash",
    },
    Project {
        name: "Trystero",
        role: "connecting the players in co-op",
        licence: "MIT",
        page: "https://github.com/dmotz/trystero",
    },
    Project {
        name: "ewebsock",
        role: "talking to the co-op server",
        licence: "MIT or Apache-2.0",
        page: "https://github.com/rerun-io/ewebsock",
    },
    Project {
        name: "Phoenix",
        role: "the co-op server",
        licence: "MIT",
        page: "https://phoenixframework.org",
    },
    Project {
        name: "Elixir",
        role: "the language of the co-op server",
        licence: "Apache-2.0",
        page: "https://elixir-lang.org",
    },
    Project {
        name: "Bandit",
        role: "the co-op server's connections",
        licence: "MIT",
        page: "https://github.com/mtrudel/bandit",
    },
    Project {
        name: "Fira Mono",
        role: "the font",
        licence: "OFL-1.1",
        page: "https://github.com/mozilla/Fira",
    },
];

const GAP: f32 = 5.;
const SMALL_TEXT: f32 = 16.;
const DETAILS_COLOR: Color = Color::srgb(0.75, 0.75, 0.75);

fn about_setup(mut commands: Commands, layout: Res<Layout>) {
    // small enough for a phone to show every line in one piece
    let credits_size = if layout.is_phone() { SMALL_TEXT } else { 20. };

    commands
        .spawn((OnAboutMenuScreen, Arranged::new(background)))
        .with_children(|parent| {
            parent.spawn(Arranged::new(top)).with_children(|top| {
                let back = (MenuButtonAction::MainMenu, AutoFocus);
                spawn_button(top, back, BUTTON_SIZE, "Back To Menu");
                top.spawn((BackgroundColor(PANEL_COLOR), Arranged::new(credits_panel)))
                    .with_children(|credits| {
                        for thing in ["Game", "Art", "Music"] {
                            credits.spawn((
                                Text::new(format!("{thing} by RiceL123!!! WHoooo!! the goat!!")),
                                TextFont::from_font_size(credits_size),
                            ));
                        }
                    });
            });
            parent
                .spawn((
                    BackgroundColor(PANEL_COLOR),
                    Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(8.),
                        padding: UiRect::all(Val::Px(10.)),
                        width: Val::Percent(95.),
                        max_width: Val::Px(944.),
                        ..default()
                    },
                ))
                .with_children(|panel| {
                    panel.spawn((
                        Text::new("Made with open source"),
                        TextFont::from_font_size(20.),
                    ));
                    panel
                        .spawn(Arranged::new(project_list))
                        .with_children(|list| {
                            for project in &PROJECTS {
                                spawn_project(list, project);
                            }
                        });
                });
        });
}

fn spawn_project(list: &mut ChildSpawnerCommands<'_>, project: &Project) {
    let details = |text| {
        (
            Text::new(text),
            TextFont::from_font_size(SMALL_TEXT),
            TextColor(DETAILS_COLOR),
        )
    };
    let mut card = list.spawn((
        BackgroundColor(NORMAL_BUTTON),
        Node {
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            padding: UiRect::horizontal(Val::Px(12.)),
            border_radius: BorderRadius::all(Val::Px(6.)),
            ..default()
        },
    ));
    card.with_children(|card| {
        card.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        })
        .with_children(|line| {
            let mut name = line.spawn((
                Text::new(project.name),
                TextFont::from_font_size(SMALL_TEXT),
            ));
            if cfg!(target_arch = "wasm32") {
                // `Underline` is too thin to be drawn on small phones
                let border = UiRect::bottom(Val::Px(1.5));
                name.insert((
                    Node {
                        border,
                        ..default()
                    },
                    BorderColor::all(Color::WHITE),
                ));
            }
            line.spawn(details(project.licence));
        });
        card.spawn(details(project.role));
    });

    // only a browser can open the pages
    #[cfg(target_arch = "wasm32")]
    card.insert((
        super::links::Link(project.page),
        Button,
        Hovered::default(),
        TabIndex(0),
    ));
}

fn background(layout: &Layout) -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        row_gap: Val::Px(if layout.is_phone() { 10. } else { 20. }),
        // percentages would let the text stretch the whole screen
        height: Val::Vh(100.),
        width: Val::Vw(100.),
        ..default()
    }
}

/// On a phone on its side, the button and the credits share the little height there is.
fn top(layout: &Layout) -> Node {
    Node {
        flex_direction: match layout.is_low() {
            true => FlexDirection::Row,
            false => FlexDirection::Column,
        },
        align_items: AlignItems::Center,
        justify_content: JustifyContent::SpaceEvenly,
        row_gap: Val::Px(if layout.is_phone() { 10. } else { 20. }),
        width: Val::Percent(100.),
        ..default()
    }
}

fn credits_panel(layout: &Layout) -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: Val::Px(if layout.is_phone() { 4. } else { 8. }),
        padding: UiRect::axes(Val::Px(20.), Val::Px(10.)),
        ..default()
    }
}

fn project_list(layout: &Layout) -> Node {
    let columns = if layout.portrait { 1 } else { 2 };
    let rows = PROJECTS.len().div_ceil(columns);
    // everything above the list, and a margin
    let taken = match (layout.is_low(), layout.is_phone()) {
        (true, _) => 160.,
        (false, true) => 230.,
        (false, false) => 310.,
    };
    let height = (layout.ui_size.y - taken) / rows as f32 - GAP;
    Node {
        display: Display::Grid,
        // the second column goes on where the first one ends, like the arrow keys do
        grid_auto_flow: GridAutoFlow::Column,
        grid_template_columns: RepeatedGridTrack::flex(columns as u16, 1.),
        grid_template_rows: RepeatedGridTrack::px(rows as u16, height.clamp(40., 56.)),
        row_gap: Val::Px(GAP),
        column_gap: Val::Px(GAP),
        width: Val::Percent(100.),
        ..default()
    }
}
