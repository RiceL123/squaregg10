//! A skin that the player makes: a colour for egg 1, one for egg 9, and a pattern. The eggs in
//! between get the colours in between.

use bevy::prelude::*;

use crate::{eggs::NUMBERS, skins::Pixel};

#[derive(Reflect, Clone, Copy, PartialEq, Debug)]
pub struct OwnSkin {
    pub first: EggColor,
    pub last: EggColor,
    pub pattern: Pattern,
}

/// One of the colours there is to choose from. Out of range, as it can be when it was saved by
/// something else, it's the last one.
#[derive(Reflect, Clone, Copy, PartialEq, Debug)]
pub struct EggColor {
    pub hue: u8,
    pub tone: u8,
}

#[derive(Reflect, Clone, Copy, PartialEq, Debug)]
pub enum Pattern {
    Plain,
    Spots,
    Bands,
    Zigzag,
}

impl Default for OwnSkin {
    fn default() -> Self {
        Self {
            first: EggColor { hue: 2, tone: 0 },
            last: EggColor { hue: 9, tone: 2 },
            pattern: Pattern::Spots,
        }
    }
}

/// All around the colour circle, and grey.
pub const HUES: usize = 12;
const FIRST_HUE: f32 = 20.;

/// The lightness and the chroma, from pale to dark.
const TONES: [(f32, f32); 6] = [
    (0.95, 0.035),
    (0.87, 0.09),
    (0.77, 0.15),
    (0.66, 0.19),
    (0.5, 0.17),
    (0.36, 0.1),
];
pub const TONE_COUNT: usize = TONES.len();

impl EggColor {
    fn oklch(self) -> Oklcha {
        let (lightness, chroma) = TONES[(self.tone as usize).min(TONE_COUNT - 1)];
        let hue = (self.hue as usize).min(HUES - 1);
        let is_grey = hue == HUES - 1;
        Oklcha::lch(
            lightness,
            if is_grey { 0. } else { chroma },
            FIRST_HUE + hue as f32 * 360. / (HUES - 1) as f32,
        )
    }

    pub fn color(self) -> Srgba {
        displayable(self.oklch())
    }
}

/// Less colourful than asked for, where a screen can't show that.
fn displayable(mut color: Oklcha) -> Srgba {
    loop {
        let shown = Srgba::from(color);
        let fits = |channel: f32| (-0.001..=1.001).contains(&channel);
        if color.chroma < 0.001 || shown.to_f32_array_no_alpha().into_iter().all(fits) {
            return Srgba::from_vec4(shown.to_vec4().clamp(Vec4::ZERO, Vec4::ONE));
        }
        color.chroma *= 0.96;
    }
}

const DARK_NUMBER: Srgba = Srgba::new(0.1, 0.1, 0.1, 1.);
const LIGHT_NUMBER: Srgba = Srgba::WHITE;
/// What is needed to read a number well, from 1 for the same colour to 21 for black on white.
const LEAST_CONTRAST: f32 = 4.5;

fn contrast(a: Srgba, b: Srgba) -> f32 {
    let [a, b] = [a, b].map(|color| LinearRgba::from(color).luminance() + 0.05);
    a.max(b) / a.min(b)
}

/// What one of the eggs gets painted with.
pub struct OwnEgg {
    shell: Srgba,
    /// What the pattern is painted in.
    accent: Srgba,
    pattern: Pattern,
    pub number_color: Srgba,
}

impl OwnSkin {
    pub fn egg(&self, number: i32) -> OwnEgg {
        let (mut first, mut last) = (self.first.oklch(), self.last.oklch());
        // grey has no hue of its own
        if first.chroma == 0. {
            first.hue = last.hue;
        } else if last.chroma == 0. {
            last.hue = first.hue;
        }
        let mut color = first.mix(&last, (number - 1) as f32 / (NUMBERS - 1) as f32);

        // on a few shades neither a dark nor a light number would be clear enough
        let (shell, number_color) = loop {
            let shell = displayable(color);
            let readable = [DARK_NUMBER, LIGHT_NUMBER]
                .into_iter()
                .find(|number| contrast(*number, shell) >= LEAST_CONTRAST);
            if let Some(number_color) = readable {
                break (shell, number_color);
            }
            color.lightness += 0.01;
        };

        // paler on dark eggs and darker on light ones
        let step = if color.lightness > 0.72 { -0.16 } else { 0.17 };
        let accent = displayable(Oklcha {
            lightness: color.lightness + step,
            ..color
        });
        OwnEgg {
            shell,
            accent,
            pattern: self.pattern,
            number_color,
        }
    }
}

/// How light the shell is in `egg.png`, where neither light nor shadow falls on it.
const SHELL_GREEN: f32 = 198. / 255.;

impl OwnEgg {
    pub fn paint(&self, pixel: Pixel) -> Srgba {
        let painted = self.pattern.covers(pixel.position);
        let mut color = self.shell.mix(&self.accent, painted);

        let light = pixel.color.green / SHELL_GREEN;
        color = match light < 1. {
            true => color * light,
            false => color.mix(&Srgba::WHITE, (2.5 * (light - 1.)).min(1.)),
        };
        pixel
            .color
            .mix(&color, pixel.shell())
            .with_alpha(pixel.color.alpha)
    }
}

/// Where the spots are, and their size. Like the other patterns, they leave room for the number.
const SPOTS: [Vec3; 12] = [
    Vec3::new(-0.06, 0.7, 0.1),
    Vec3::new(-0.34, 0.42, 0.12),
    Vec3::new(0.02, 0.4, 0.08),
    Vec3::new(0.47, 0.29, 0.1),
    Vec3::new(-0.52, 0.08, 0.09),
    Vec3::new(0.56, -0.06, 0.12),
    Vec3::new(-0.5, -0.3, 0.12),
    Vec3::new(0.46, -0.42, 0.08),
    Vec3::new(-0.32, -0.62, 0.1),
    Vec3::new(0.04, -0.58, 0.08),
    Vec3::new(0.34, -0.7, 0.12),
    Vec3::new(-0.04, -0.84, 0.09),
];

impl Pattern {
    pub const ALL: [Pattern; 4] = [
        Pattern::Plain,
        Pattern::Spots,
        Pattern::Bands,
        Pattern::Zigzag,
    ];

    /// From 0 to 1, at a place on the egg.
    fn covers(self, position: Vec2) -> f32 {
        // with soft edges
        let inside = |distance: f32| (distance / 0.03 + 0.5).clamp(0., 1.);
        let band = |y: f32, middle: f32, half: f32| inside(half - (y - middle).abs());

        match self {
            Pattern::Plain => 0.,
            Pattern::Spots => SPOTS
                .iter()
                .map(|spot| inside(spot.z - position.distance(spot.xy())))
                .fold(0., f32::max),
            Pattern::Bands => {
                // bent, as they go around the egg
                let y = position.y - 0.22 * position.x * position.x;
                band(y, 0.6, 0.06)
                    .max(band(y, 0.38, 0.08))
                    .max(band(y, -0.6, 0.08))
                    .max(band(y, -0.82, 0.06))
            }
            Pattern::Zigzag => {
                let y = position.y - 0.12 * position.x * position.x;
                let zigzag = 0.18 * ((position.x / 0.3).rem_euclid(1.) - 0.5).abs();
                band(y + zigzag, 0.46, 0.055)
                    .max(band(y + zigzag, 0.66, 0.035))
                    .max(band(y + zigzag, -0.54, 0.055))
                    .max(band(y + zigzag, -0.74, 0.035))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_color() -> impl Iterator<Item = EggColor> {
        (0..HUES as u8)
            .flat_map(|hue| (0..TONE_COUNT as u8).map(move |tone| EggColor { hue, tone }))
    }

    #[test]
    fn every_number_can_be_read_on_every_own_skin() {
        for first in every_color() {
            for last in every_color() {
                let skin = OwnSkin {
                    first,
                    last,
                    pattern: Pattern::Plain,
                };
                for number in 1..=NUMBERS {
                    let egg = skin.egg(number);
                    let contrast = contrast(egg.shell, egg.number_color);
                    assert!(
                        contrast >= LEAST_CONTRAST,
                        "{contrast} on {number}: {skin:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn patterns_leave_room_for_the_number() {
        for pattern in Pattern::ALL {
            for x in -27..=27 {
                for y in -42..=24 {
                    let position = Vec2::new(x as f32, y as f32) / 100.;
                    assert_eq!(pattern.covers(position), 0., "{pattern:?} at {position}");
                }
            }
        }
    }

    #[test]
    fn colors_that_do_not_exist_are_still_colors() {
        let color = EggColor {
            hue: 200,
            tone: 200,
        };
        assert_eq!(
            color.color(),
            EggColor {
                hue: HUES as u8 - 1,
                tone: TONE_COUNT as u8 - 1
            }
            .color()
        );
    }
}
