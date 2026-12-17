//! The skins that replace the colours of the egg, instead of only changing them a bit.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::{shell::*, Pixel};

pub fn rainbow(pixel: Pixel) -> Srgba {
    const HUES: Colors = colors([
        0xff6f61, 0xff9a3c, 0xffd23f, 0x8fd14f, 0x2fc79a, 0x4cc3f0, 0x6f9bff, 0xb388ff, 0xff85c8,
    ]);
    coat(pixel, |_| pixel.pick(&HUES))
}

pub fn easter(pixel: Pixel) -> Srgba {
    const SHELL: Colors = colors([
        0xfff3bf, 0xffcf96, 0xffb3a7, 0xffb6de, 0xd6bdff, 0xb0c8ff, 0xa6e6f7, 0xa6ecc6, 0xd2ee92,
    ]);
    const PAINT: Colors = colors([
        0xf2739b, 0x3fa7d6, 0x8e6bd8, 0x2fae8f, 0xf2a03d, 0xe8618c, 0x7a6bdb, 0xef7f4d, 0x4e94e0,
    ]);
    coat(pixel, |place| {
        let (shell, paint) = (pixel.pick(&SHELL), pixel.pick(&PAINT));
        let (top, bottom) = (1., -0.62);
        let (white, color) = match pixel.number % 3 {
            1 => {
                let wave = 0.12 * zigzag(place.x, 8.);
                let line = |height: f32| band(place.y - wave, height, 0.17);
                (
                    line(top + 0.24).max(line(bottom - 0.18)),
                    line(top - 0.04).max(line(bottom + 0.1)),
                )
            }
            2 => {
                let bands = band(place.y, top, 0.36).max(band(place.y, bottom, 0.36));
                let row = |height, count| dots(place, height, count, 0.11);
                (row(top, 10.).max(row(bottom, 14.)), bands)
            }
            _ => {
                let line = |height| band(place.y, height, 0.14);
                (
                    line(top + 0.1).max(line(bottom - 0.1)),
                    line(top - 0.12)
                        .max(line(bottom + 0.12))
                        .max(line(top + 0.32))
                        .max(line(bottom - 0.32)),
                )
            }
        };
        shell
            .mix(&paint, inside(color))
            .mix(&Srgba::WHITE, inside(white))
    })
}

pub fn candy(pixel: Pixel) -> Srgba {
    const FLAVORS: Colors = colors([
        0xff7f8a, 0xff9d6e, 0xffc65a, 0xc5dc5e, 0x73d69a, 0x62d2dd, 0x7fb4ff, 0xb79bff, 0xff90d2,
    ]);
    coat(pixel, |place| {
        let stripe = (repeat(place.x * 8. / TAU + place.y * 0.9) - 0.5).abs();
        let stripe = inside((stripe - 0.25) * 0.7);
        let strength = 0.2 + 0.7 * pixel.away_from_number();
        pixel.pick(&FLAVORS).mix(&Srgba::WHITE, stripe * strength)
    })
}

pub fn chocolate(pixel: Pixel) -> Srgba {
    const CHOCOLATE: Colors = colors([
        0x9c6038, 0x935834, 0x895030, 0x7e482b, 0x734027, 0x673822, 0x5a301e, 0x4d281a, 0x402016,
    ]);
    const ICING: Colors = colors([
        0xfff4dc, 0xffd873, 0xffb066, 0xff8f8f, 0xff9fd0, 0xcdaaff, 0x9ccbff, 0x8ce6d0, 0xc3ea85,
    ]);
    /// Where it runs down next to the number, how far and how wide.
    const DRIPS: [Vec3; 5] = [
        Vec3::new(-1.45, 0.5, 0.3),
        Vec3::new(-0.89, 0.75, 0.26),
        Vec3::new(-0.15, 0.1, 0.3),
        Vec3::new(0.85, 0.42, 0.26),
        Vec3::new(1.35, 0.85, 0.28),
    ];
    coat(pixel, |place| {
        let place = pixel.flip_every_other(place);
        let drips = DRIPS.iter().map(|drip| {
            let across = (place.x - drip.x) / drip.z;
            drip.y * (1. - across * across).max(0.).sqrt()
        });
        let depth = place.y - 0.95 + drips.fold(0., f32::max);
        pixel
            .pick(&CHOCOLATE)
            .mix(&Srgba::BLACK, 0.3 * inside(depth + 0.08))
            .mix(&pixel.pick(&ICING), inside(depth))
    })
}

pub fn dino(pixel: Pixel) -> Srgba {
    const COLORS: Colors = colors([
        0x6cbc36, 0x1fb593, 0x2fa8dc, 0x4a78e6, 0x8d5fe0, 0xd256c4, 0xec4d6e, 0xf2792b, 0xe0ab12,
    ]);
    const SPOTS: [Vec3; 7] = [
        Vec3::new(-0.45, 1.1, 0.32),
        Vec3::new(1.05, 0.72, 0.3),
        Vec3::new(-1.15, 0.4, 0.36),
        Vec3::new(1.05, -0.05, 0.38),
        Vec3::new(-0.95, -0.5, 0.36),
        Vec3::new(0.3, -0.75, 0.3),
        Vec3::new(1.3, -0.9, 0.3),
    ];
    coat(pixel, |place| {
        let color = pixel.pick(&COLORS);
        let place = pixel.flip_every_other(place);
        let spots = SPOTS.iter().map(|spot| dot(place, spot.xy(), spot.z));
        rgb(0xfffaf0)
            .mix(&color, 0.12)
            .mix(&color, inside(spots.fold(f32::MIN, f32::max)))
    })
}

pub fn dragon(pixel: Pixel) -> Srgba {
    const SCALES: Colors = colors([
        0x2f7d32, 0x0f7f6b, 0x0f7796, 0x2f66b5, 0x5a50bd, 0x8a3fb0, 0xb0307f, 0xb93236, 0xa85210,
    ]);
    coat(pixel, |place| {
        let place = place / Vec2::new(TAU / 12., 0.4);
        let row = place.y.floor();
        // how far down a scale this is, with 1 at its rounded edge
        let down = |row: f32| {
            let x = repeat(place.x + 0.5 * row) - 0.5;
            2. * x * x + (row - place.y).max(0.)
        };
        // every scale lies on top of the two below it
        let above = down(row + 1.);
        let shade = if above < 1. { above } else { down(row) };
        let strength = 0.12 + 0.38 * pixel.away_from_number();
        pixel.pick(&SCALES).mix(&Srgba::BLACK, shade * strength)
    })
}

pub fn quail(pixel: Pixel) -> Srgba {
    const SHELL: Colors = colors([
        0xfbf5e6, 0xf3e3c0, 0xecc48f, 0xd9c87c, 0xc0c795, 0xb3cdaf, 0xa0cec7, 0x90c2d6, 0x8aaed4,
    ]);
    coat(pixel, |place| {
        let shell = pixel.pick(&SHELL);
        let away = pixel.away_from_number();
        if away == 0. {
            return shell;
        }
        let flat = Vec2::new(place.x * place.y.cos(), place.y);
        let big = specks(flat, 0.4, 0.42, pixel.number);
        let small = specks(flat, 0.27, 0.33, -pixel.number);
        let smaller = 0.2 * (1. - away);
        shell.mix(&rgb(0x4f3222), 0.85 * inside(big.max(small) - smaller))
    })
}

pub fn treasure(pixel: Pixel) -> Srgba {
    const METALS: Colors = colors([
        0xcb7448, 0xe6977a, 0xd3994d, 0xe8b23c, 0xffd23e, 0xf6e6a2, 0xe3e6ea, 0xb5c4d6, 0x93a4c8,
    ]);
    coat(pixel, |_| {
        let up = pixel.position.dot(Vec2::new(0.45, 0.89));
        let streaks = inside(band(up, 0.46, 0.13)).max(inside(band(up, 0.58, 0.05)));
        let light = smooth((up - 0.05) * 3.) - smooth((up - 0.36) * 20.);
        let dark = smooth((up - 0.36) * 20.).max(smooth((-0.5 - up) * 4.));
        // a star with four points, beside the number
        let from_glint = (pixel.position - Vec2::new(-0.37, 0.2)).abs();
        let glint = inside(0.0035 / (from_glint.x + 0.012) - from_glint.y - 0.005);
        let metal = pixel.pick(&METALS);
        metal
            .mix(&in_shadow(metal), 0.6 * dark)
            .mix(&Srgba::WHITE, (0.5 * light).max(0.85 * streaks).max(glint))
    })
}

pub fn galaxy(pixel: Pixel) -> Srgba {
    const SKY: Colors = colors([
        0x0c3f48, 0x0f3566, 0x1a2778, 0x321f80, 0x4f1a80, 0x6b1878, 0x7a185c, 0x7e1c3e, 0x7a2d24,
    ]);
    const CLOUD: Colors = colors([
        0x27d3c3, 0x35b6ff, 0x5b8cff, 0x8a73ff, 0xb868ff, 0xe561f0, 0xff62bd, 0xff6f8c, 0xff9460,
    ]);
    coat(pixel, |_| {
        let place = pixel.position;
        let pattern = pixel.away_from_number();
        let across =
            place.dot(Vec2::new(0.6, 0.8)) + 0.08 * (place.x * 9. + pixel.number as f32).sin();
        let cloud = smooth(1. - (across.abs() - 0.02) / 0.5) * (0.3 + 0.4 * pattern);
        let stars = inside(specks(place, 0.24, 0.2, pixel.number));
        pixel
            .pick(&SKY)
            .mix(&pixel.pick(&CLOUD), cloud)
            .mix(&Srgba::WHITE, stars * pattern)
    })
}

pub fn mono(pixel: Pixel) -> Srgba {
    const GREYS: Colors = colors([
        0xffffff, 0xededed, 0xdcdcdc, 0xcccccc, 0xbcbcbc, 0xadadad, 0x9f9f9f, 0x929292, 0x868686,
    ]);
    coat(pixel, |_| pixel.pick(&GREYS))
}

/// The colours that Okabe and Ito chose so that colour-blind people can tell them apart, plus white and
/// grey, and a bit lighter where the number needs that.
pub fn color_blind_friendly(pixel: Pixel) -> Srgba {
    const OKABE_ITO: Colors = colors([
        0xffffff, 0xfbed41, 0xe0a000, 0xcb5d09, 0xb075a8, 0x1478fd, 0x6bc1ff, 0x09905f, 0xa8a8a8,
    ]);
    coat(pixel, |_| pixel.pick(&OKABE_ITO))
}
