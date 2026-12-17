//! What the eggs look like. A skin recolours `egg.png`, separately for every number, and the shape,
//! the outline and the numbers stay the same.

use bevy::prelude::*;

pub struct Skin {
    /// What it's saved as, so this must never change.
    pub id: &'static str,
    pub name: &'static str,
    pub number_color: Srgba,
    pub paint: fn(Pixel) -> Srgba,
}

/// A bit of an egg that gets its colour.
#[derive(Clone, Copy)]
pub struct Pixel {
    pub number: i32,
    /// From the middle of the picture, with 1 at its top and right and -1 at its bottom and left. The
    /// egg is as high as the picture, and narrower.
    pub position: Vec2,
    /// What it is in `egg.png`, with its light and shadow.
    pub color: Srgba,
}

impl Pixel {
    /// 1 on the shell and 0 on the outline, which is white and grey.
    pub fn shell(&self) -> f32 {
        (Hsla::from(self.color).saturation / 0.4).min(1.)
    }
}

/// The first one is for those who never picked one.
pub static SKINS: [Skin; 1] = [Skin {
    id: "natural",
    name: "Natural",
    number_color: Srgba::new(0.1, 0.1, 0.1, 1.),
    paint: natural,
}];

/// Only the colours that eggs really have: white at 1, cream, the original at 5, and brown at 9.
fn natural(pixel: Pixel) -> Srgba {
    let mut hsla = Hsla::from(pixel.color);
    let strength = pixel.shell();
    let t = (pixel.number - 5) as f32 / 4.;

    let (hue, saturation, lightness) = if t < 0. {
        (-8. * t, 1. + 0.8 * t, hsla.lightness.powf(1. + 0.62 * t))
    } else {
        (-9. * t, 1. - 0.5 * t, hsla.lightness * (1. - 0.34 * t))
    };
    hsla.hue = (hsla.hue + hue).rem_euclid(360.);
    hsla.saturation *= 1. + (saturation - 1.) * strength;
    hsla.lightness += (lightness - hsla.lightness) * strength;
    hsla.into()
}
