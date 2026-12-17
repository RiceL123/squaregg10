//! A skin that the player makes: a colour for egg 1, one for egg 9, and a pattern. The eggs in
//! between get the colours in between.

use bevy::prelude::*;

use crate::eggs::NUMBERS;

use super::{shell::*, Pixel};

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
/// From 1 for the same colour to 21 for black on white. 4.5 is enough to read a number well, and this
/// has a bit to spare for where a pattern comes close to it.
const LEAST_CONTRAST: f32 = 4.8;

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
        let step = if color.lightness > 0.7 { -0.2 } else { 0.2 };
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

impl OwnEgg {
    pub fn paint(&self, pixel: Pixel) -> Srgba {
        coat(pixel, |place| {
            let painted = inside(self.pattern.depth(place)) * pixel.away_from_number();
            self.shell.mix(&self.accent, painted)
        })
    }
}

impl Pattern {
    pub const ALL: [Pattern; 4] = [
        Pattern::Plain,
        Pattern::Spots,
        Pattern::Bands,
        Pattern::Zigzag,
    ];

    /// How far a place on the globe is inside of the painted part.
    fn depth(self, place: Vec2) -> f32 {
        let wave = 0.12 * zigzag(place.x, 8.);
        // a thick line and a thin one, above the number and below it
        let lines = |height: f32| {
            band(height, 0.9, 0.2)
                .max(band(height, 1.16, 0.09))
                .max(band(height, -0.66, 0.2))
                .max(band(height, -0.92, 0.09))
        };
        match self {
            Pattern::Plain => f32::MIN,
            Pattern::Spots => {
                let row = (place.y / 0.36).round();
                let side = if row % 2. == 0. { 0. } else { 0.3 };
                let place = place + Vec2::new(side, 0.);
                let count = 10. * (0.36 * row).cos().max(0.3);
                dots(place, 0.36 * row, count.round(), 0.12)
            }
            Pattern::Bands => lines(place.y),
            Pattern::Zigzag => lines(place.y - wave),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skins::tests::pixels_around_number;

    fn every_color() -> impl Iterator<Item = EggColor> {
        (0..HUES as u8)
            .flat_map(|hue| (0..TONE_COUNT as u8).map(move |tone| EggColor { hue, tone }))
    }

    #[test]
    fn every_number_can_be_read_on_every_own_skin() {
        let pixels = pixels_around_number();
        let mut patterns = Pattern::ALL.into_iter().cycle();
        for (i, first) in every_color().enumerate() {
            for (j, last) in every_color().enumerate() {
                let pattern = patterns.next().unwrap();
                let skin = OwnSkin {
                    first,
                    last,
                    pattern,
                };
                for number in 1..=NUMBERS {
                    let egg = skin.egg(number);
                    let worst = contrast(egg.shell, egg.number_color);
                    assert!(worst >= LEAST_CONTRAST, "{worst} on {number}: {skin:?}");
                }

                // a few of the pixels of one of the eggs
                let number = (i + j) as i32 % NUMBERS + 1;
                let egg = skin.egg(number);
                for &(position, color) in pixels.iter().skip(i + j).step_by(199) {
                    let shell = egg.paint(Pixel {
                        number,
                        position,
                        color,
                    });
                    let contrast = contrast(shell, egg.number_color);
                    assert!(contrast > 4.5, "{contrast} on {number}: {skin:?}");
                }
            }
        }
    }

    #[test]
    fn colors_that_do_not_exist_are_still_colors() {
        let color = |hue, tone| EggColor { hue, tone }.color();
        let last = color(HUES as u8 - 1, TONE_COUNT as u8 - 1);
        assert_eq!(color(200, 200), last);
    }
}
