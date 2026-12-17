use bevy::{
    asset::{io::AssetSourceBuilder, AssetMetaCheck},
    prelude::*,
    settings::SettingsPlugin,
};

mod background;
mod button;
mod controls;
mod eggs;
mod game;
mod layout;
mod menu;
mod route;
mod sfx;
mod skin_choice;
mod skins;
mod splash;
#[cfg(target_arch = "wasm32")]
mod straight_to_screen;
mod warm_up;

#[derive(Clone, Copy, Default, Eq, PartialEq, Debug, Hash, States)]
pub enum SystemState {
    Splash,
    #[default]
    Menu,
    Game,
}

fn main() {
    App::new()
        // next to the page, as they are no part of the game
        .register_asset_source("bots", AssetSourceBuilder::platform_default("bots", None))
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Squaregg".to_string(),
                        // Web only: draw into the page's canvas and fill the element around it.
                        canvas: Some("#squaregg".to_string()),
                        fit_canvas_to_parent: true,
                        ..default()
                    }),
                    ..default()
                })
                // There are no .meta files, so don't request one per asset over HTTP.
                .set(AssetPlugin {
                    meta_check: AssetMetaCheck::Never,
                    ..default()
                })
                .set(ImagePlugin::default_nearest()),
        )
        .register_type::<controls::Controls>()
        .register_type::<game::replay::SavedReplays>()
        .register_type::<skin_choice::SkinChoice>()
        .add_plugins(SettingsPlugin::new("io.github.ricel123.squaregg10"))
        .init_state::<SystemState>()
        .add_systems(Startup, setup)
        .add_plugins((
            #[cfg(target_arch = "wasm32")]
            straight_to_screen::straight_to_screen_plugin,
            layout::layout_plugin,
            button::button_plugin,
            eggs::eggs_plugin,
            background::background_plugin,
            sfx::sfx_plugin,
            splash::splash_plugin,
            menu::menu_plugin,
            game::game_plugin,
            route::route_plugin,
            warm_up::warm_up_plugin,
        ))
        .run();
}

fn setup(mut commands: Commands) {
    // everything is made of textures with soft edges already, and on a phone or a laptop with many
    // pixels this is most of the work of drawing them
    commands.spawn((
        Camera2d,
        Msaa::Off,
        #[cfg(target_arch = "wasm32")]
        straight_to_screen::render_graph(),
    ));
}

// Generic system that takes a component as a parameter, and will despawn all entities with that component
pub fn despawn_screen<T: Component>(to_despawn: Query<Entity, With<T>>, mut commands: Commands) {
    for entity in &to_despawn {
        commands.entity(entity).despawn();
    }
}
