//! What the eggs look like. A skin recolours `egg.png`, separately for every number, and the shape,
//! the outline and the numbers stay the same.

use bevy::prelude::*;

pub mod own;
mod painted;
mod shell;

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

const INK: Srgba = Srgba::new(0.1, 0.1, 0.1, 1.);
const CREAM: Srgba = Srgba::new(1., 0.98, 0.94, 1.);

const fn skin(
    id: &'static str,
    name: &'static str,
    number_color: Srgba,
    paint: fn(Pixel) -> Srgba,
) -> Skin {
    Skin {
        id,
        name,
        number_color,
        paint,
    }
}

/// The first one is for those who never picked one.
pub static SKINS: [Skin; 12] = [
    skin("natural", "Natural", INK, natural),
    skin("rainbow", "Rainbow", INK, painted::rainbow),
    skin("easter", "Easter", INK, painted::easter),
    skin("candy", "Candy", INK, painted::candy),
    skin("chocolate", "Chocolate", CREAM, painted::chocolate),
    skin("dino", "Dino", INK, painted::dino),
    skin("dragon", "Dragon", CREAM, painted::dragon),
    skin("quail", "Quail", INK, painted::quail),
    skin("treasure", "Treasure", INK, painted::treasure),
    skin("galaxy", "Galaxy", CREAM, painted::galaxy),
    skin("mono", "Mono", INK, painted::mono),
    skin(
        "colorblind",
        "Colour-blind friendly",
        Srgba::new(0.02, 0.02, 0.02, 1.),
        painted::color_blind_friendly,
    ),
];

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

#[cfg(test)]
pub mod tests {
    use bevy::{
        asset::RenderAssetUsages,
        image::{CompressedImageFormats, ImageSampler, ImageType},
    };

    use super::*;
    use crate::eggs::NUMBERS;

    #[test]
    fn natural_is_first_and_ids_are_unique() {
        assert_eq!(SKINS[0].id, "natural");
        for (i, skin) in SKINS.iter().enumerate() {
            assert!(SKINS[..i].iter().all(|other| other.id != skin.id));
        }
    }

    /// The part of the egg that has the number, and a bit around it.
    pub fn pixels_around_number() -> Vec<(Vec2, Srgba)> {
        let egg = Image::from_buffer(
            include_bytes!("../assets/egg.png"),
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::Default,
            RenderAssetUsages::default(),
        )
        .unwrap();
        let place = Rect::from_center_half_size(Vec2::new(0., -0.085), Vec2::new(0.26, 0.375));
        let size = egg.size();
        let pixels = (0..size.x * size.y).filter_map(|i| {
            let at = UVec2::new(i % size.x, i / size.x);
            let position = ((at.as_vec2() + 0.5) / size.as_vec2() * 2. - 1.) * Vec2::new(1., -1.);
            let color = egg.get_color_at(at.x, at.y).unwrap().to_srgba();
            place.contains(position).then_some((position, color))
        });
        pixels.collect()
    }

    #[test]
    fn numbers_are_easy_to_read() {
        let pixels = pixels_around_number();
        for skin in &SKINS {
            let text = skin.number_color.luminance() + 0.05;
            for number in 1..=NUMBERS {
                let contrasts = pixels.iter().map(|&(position, color)| {
                    let shell = (skin.paint)(Pixel {
                        number,
                        position,
                        color,
                    });
                    let shell = shell.luminance() + 0.05;
                    (text / shell).max(shell / text)
                });
                let worst = contrasts.fold(f32::MAX, f32::min);
                assert!(worst > 4.5, "{} {number}: {worst}", skin.id);
            }
        }
    }
}
