//! The main menu slides in from beside the screen, like on springs.

use bevy::{prelude::*, ui::UiSystems};

pub fn slide_in_plugin(app: &mut App) {
    // between the systems that look at where the nodes are and the layout that puts them there
    app.add_systems(PostUpdate, slide_in.before(UiSystems::Prepare));
}

/// How soon the springs calm down. With this they swing past their place by a tenth of the way.
const DAMPING: f32 = 0.8;
/// How far they have turned when they are less than a pixel away from it.
const SETTLED: f32 = 3. * std::f32::consts::PI;
/// The frame that puts the art on the graphics card takes long, and would swallow half the slide.
const LONGEST_FRAME: f32 = 0.05;

/// Slides a node to its place. It's gone once the node is there.
#[derive(Component)]
#[require(UiTransform)]
pub struct SlideIn {
    from: f32,
    delay: f32,
    speed: f32,
    age: f32,
}

impl SlideIn {
    /// Starts `from` to the right of the node's place, after `delay` seconds. `speed` is in radians
    /// per second, and the node first gets to its place after a quarter turn.
    pub fn new(from: f32, delay: f32, speed: f32) -> Self {
        Self {
            from,
            delay,
            speed,
            age: 0.,
        }
    }

    fn turned(&self) -> f32 {
        (self.age - self.delay).max(0.) * self.speed
    }

    /// How far to the right of its place the node is.
    pub fn offset(&self) -> f32 {
        let turned = self.turned();
        self.from * (-DAMPING * turned).exp() * turned.cos()
    }
}

fn slide_in(
    mut commands: Commands,
    time: Res<Time>,
    asset_server: Res<AssetServer>,
    mut sliding: Query<(Entity, &mut SlideIn, &mut UiTransform, Option<&ImageNode>)>,
) {
    for (entity, mut slide, mut transform, image) in &mut sliding {
        // an image that is still loading would miss its entrance
        if image.is_none_or(|image| asset_server.is_loaded(&image.image)) {
            slide.age += time.delta_secs().min(LONGEST_FRAME);
        }

        let mut offset = slide.offset();
        if slide.turned() > SETTLED {
            offset = 0.;
            commands.entity(entity).remove::<SlideIn>();
        }
        transform.set_if_neq(UiTransform::from_translation(Val2::px(offset, 0.)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slide_swings_past_its_place_once_and_settles() {
        let offset = |age| {
            let mut slide = SlideIn::new(1000., 0.5, 8.);
            slide.age = age;
            slide.offset()
        };
        assert_eq!(offset(0.), 1000.);
        assert_eq!(offset(0.5), 1000.);

        let offsets: Vec<f32> = (50..250).map(|age| offset(age as f32 / 100.)).collect();
        let furthest = offsets.iter().copied().fold(f32::INFINITY, f32::min);
        assert!((-120.0..-80.).contains(&furthest));
        assert!(offset(0.5 + SETTLED / 8.).abs() < 1.);
    }
}
