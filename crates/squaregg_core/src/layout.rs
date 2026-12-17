//! How the screen is used, from a phone held upright to a big monitor.

use bevy::{prelude::*, ui::UiSystems, window::PrimaryWindow};

pub fn layout_plugin(app: &mut App) {
    app.insert_resource(Touchscreen(is_touchscreen()))
        .init_resource::<Layout>()
        .add_systems(PreStartup, update_layout)
        .add_systems(PreUpdate, update_layout)
        // after everything that spawns a screen
        .add_systems(PostUpdate, arrange.before(UiSystems::Prepare));
}

/// Only changes when the window does, so `resource_changed::<Layout>` is the moment to adjust to it.
#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub struct Layout {
    /// The window is higher than it is wide.
    pub portrait: bool,
    /// The window in the pixels that UI nodes are measured in, which are smaller on small screens.
    pub ui_size: Vec2,
}

/// The device is mainly used by touching it, so it probably has no keyboard.
#[derive(Resource)]
pub struct Touchscreen(pub bool);

/// The UI shrinks on screens that are smaller than this, and never grows.
const SMALLEST_LANDSCAPE: Vec2 = Vec2::new(900., 500.);
const SMALLEST_PORTRAIT: Vec2 = Vec2::new(480., 800.);

impl Default for Layout {
    fn default() -> Self {
        Self::new(Vec2::new(1280., 720.)).0
    }
}

impl Layout {
    /// Also returns how much the UI is scaled.
    fn new(window: Vec2) -> (Self, f32) {
        let portrait = window.y > window.x;
        let smallest = match portrait {
            true => SMALLEST_PORTRAIT,
            false => SMALLEST_LANDSCAPE,
        };
        let scale = (window / smallest).min_element().clamp(0.1, 1.);
        let layout = Self {
            portrait,
            ui_size: window / scale,
        };
        (layout, scale)
    }

    /// A phone on its side: wide enough, but there is little room from top to bottom.
    pub fn is_low(&self) -> bool {
        !self.portrait && self.ui_size.y < 600.
    }

    /// A phone held either way, as opposed to a tablet or a monitor.
    pub fn is_phone(&self) -> bool {
        self.is_low() || (self.portrait && self.ui_size.x < 700.)
    }
}

/// A node that depends on how the screen is used, and changes along when a phone is turned.
#[derive(Component)]
#[require(Node)]
pub struct Arranged(Box<dyn Fn(&Layout) -> Node + Send + Sync>);

impl Arranged {
    pub fn new(node: impl Fn(&Layout) -> Node + Send + Sync + 'static) -> Self {
        Self(Box::new(node))
    }
}

fn arrange(layout: Res<Layout>, mut nodes: Query<(Ref<Arranged>, &mut Node)>) {
    for (arranged, mut node) in &mut nodes {
        if layout.is_changed() || arranged.is_added() {
            *node = arranged.0(&layout);
        }
    }
}

fn update_layout(
    window: Single<&Window, With<PrimaryWindow>>,
    mut layout: ResMut<Layout>,
    mut ui_scale: ResMut<UiScale>,
) {
    let (new, scale) = Layout::new(window.size().max(Vec2::ONE));
    layout.set_if_neq(new);
    if ui_scale.0 != scale {
        ui_scale.0 = scale;
    }
}

#[cfg(target_arch = "wasm32")]
fn is_touchscreen() -> bool {
    web_sys::window()
        .and_then(|window| window.match_media("(pointer: coarse)").ok()?)
        .is_some_and(|query| query.matches())
}

#[cfg(not(target_arch = "wasm32"))]
fn is_touchscreen() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phones_get_a_smaller_ui_and_monitors_keep_theirs() {
        let (upright, scale) = Layout::new(Vec2::new(390., 844.));
        assert!(upright.portrait && upright.is_phone() && scale < 1.);
        assert!(upright.ui_size.x >= 479. && upright.ui_size.y >= 799.);

        let (sideways, scale) = Layout::new(Vec2::new(844., 390.));
        assert!(sideways.is_low() && scale < 1.);

        let (monitor, scale) = Layout::new(Vec2::new(1920., 1080.));
        assert!(!monitor.portrait && !monitor.is_phone() && scale == 1.);
    }
}
