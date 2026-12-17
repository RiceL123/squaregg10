//! What the painted skins share: the shape and the light of the egg, and some patterns.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::Pixel;

pub type Colors = [Srgba; 9];

pub const fn rgb(hex: u32) -> Srgba {
    Srgba::rgb(
        (hex >> 16 & 255) as f32 / 255.,
        (hex >> 8 & 255) as f32 / 255.,
        (hex & 255) as f32 / 255.,
    )
}

pub const fn colors(hex: [u32; 9]) -> Colors {
    let mut colors = [Srgba::WHITE; 9];
    let mut i = 0;
    while i < 9 {
        colors[i] = rgb(hex[i]);
        i += 1;
    }
    colors
}

impl Pixel {
    pub fn pick(&self, colors: &Colors) -> Srgba {
        colors[(self.number - 1) as usize]
    }

    /// 0 behind the number, where a pattern would make it hard to read, and 1 away from it.
    pub fn away_from_number(&self) -> f32 {
        let from_number = (self.position - Vec2::new(0., -0.08)) / Vec2::new(0.27, 0.39);
        // between a circle and a square
        let squared = from_number * from_number;
        smooth((squared.length().sqrt() - 1.1) / 0.35)
    }

    /// Mirrors a pattern for every other number, so that not every egg is the same.
    pub fn flip_every_other(&self, place: Vec2) -> Vec2 {
        let side = if self.number % 2 == 0 { -1. } else { 1. };
        place * Vec2::new(side, 1.)
    }

    /// Where on the shell this is, as if the egg were a globe that we look at from a bit above: how far
    /// around (0 is in the middle, and higher to the right) and how high (from the equator), in radians.
    fn on_globe(&self) -> Vec2 {
        const MIDDLE: Vec2 = Vec2::new(0.013, -0.13);
        const TILT: Vec2 = Vec2::new(0.966, 0.259);

        let from_middle = self.position - MIDDLE;
        let height = if from_middle.y > 0. { 0.9 } else { 0.75 };
        let flat = (from_middle / Vec2::new(0.645, height)).clamp_length_max(1.);
        let depth = (1. - flat.length_squared()).max(0.).sqrt();

        let up = flat.y * TILT.x + depth * TILT.y;
        let front = depth * TILT.x - flat.y * TILT.y;
        Vec2::new(flat.x.atan2(front), up.clamp(-1., 1.).asin())
    }
}

/// Paints the shell with the light and the shadow of the original, and leaves the outline as it is.
/// `paint` gets a place on the globe.
pub fn coat(pixel: Pixel, paint: impl FnOnce(Vec2) -> Srgba) -> Srgba {
    let original = pixel.color;
    if original.alpha == 0. {
        return original;
    }
    // `shell` is almost half on the dark part of the outline, which is slightly brown
    let coverage = ((pixel.shell() - 0.6) / 0.4).clamp(0., 1.);
    if coverage == 0. {
        return original;
    }

    // in the original, blue is 0.24 in the shadow, 0.56 in the light and 0.82 where it shines
    let shadow = ((0.56 - original.blue) / 0.32).clamp(0., 1.);
    let shine = ((original.blue - 0.56) / 0.26).clamp(0., 1.);
    let color = paint(pixel.on_globe());
    let color = color
        .mix(&in_shadow(color), shadow)
        .mix(&Srgba::WHITE, shine * 0.7);
    original.mix(&color, coverage).with_alpha(original.alpha)
}

/// Darker, and more colourful, like in the original.
pub fn in_shadow(color: Srgba) -> Srgba {
    let shade = |channel: f32| channel * (0.45 + 0.35 * channel);
    Srgba::rgb(shade(color.red), shade(color.green), shade(color.blue))
}

pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// From 0 to 1, over and over. Like `rem_euclid(1.)`, which is slow in browsers.
pub fn repeat(t: f32) -> f32 {
    t - t.floor()
}

/// 1 inside and 0 outside of something, given how far inside this is, with a soft edge of about a pixel.
pub fn inside(depth: f32) -> f32 {
    (depth / 0.02 + 0.5).clamp(0., 1.)
}

/// How far `height` is inside of a band that's `width` wide, with its middle at `middle`.
pub fn band(height: f32, middle: f32, width: f32) -> f32 {
    width / 2. - (height - middle).abs()
}

/// How far `place` is inside of a dot on the globe.
pub fn dot(place: Vec2, middle: Vec2, radius: f32) -> f32 {
    let distance = (place - middle) * Vec2::new(middle.y.cos(), 1.);
    radius - distance.length()
}

/// How far `place` is inside of the nearest of `count` dots that go around the globe at `height`.
pub fn dots(place: Vec2, height: f32, count: f32, radius: f32) -> f32 {
    let step = TAU / count;
    let nearest = (place.x / step).round() * step;
    dot(place, Vec2::new(nearest, height), radius)
}

/// From -1 to 1 and back, `count` times around the globe.
pub fn zigzag(around: f32, count: f32) -> f32 {
    (repeat(around / TAU * count) * 2. - 1.).abs() * 2. - 1.
}

/// Three numbers between 0 and 1 that are always the same for the same cell.
fn random(cell: IVec2, seed: i32) -> Vec3 {
    let mut hash = (cell.x as u32).wrapping_mul(0x9e3779b1)
        ^ (cell.y as u32).wrapping_mul(0x85ebca77)
        ^ (seed as u32).wrapping_mul(0xc2b2ae3d);
    hash = (hash ^ hash >> 15).wrapping_mul(0x2c1b3c6d);
    hash = (hash ^ hash >> 12).wrapping_mul(0x297a2d39);
    hash ^= hash >> 15;
    (UVec3::new(hash, hash >> 10, hash >> 20) & 1023).as_vec3() / 1023.
}

/// How far `place` is inside of the nearest of some scattered specks. There's one in every square with
/// sides of `spacing`, with a radius of up to `size` times that, which has to be below 0.6.
pub fn specks(place: Vec2, spacing: f32, size: f32, seed: i32) -> f32 {
    let place = place / spacing;
    let nearby = (place - 0.5).floor().as_ivec2();
    let mut deepest = f32::MIN;
    for i in 0..4 {
        let cell = nearby + IVec2::new(i & 1, i >> 1);
        let random = random(cell, seed);
        let middle = cell.as_vec2() + 0.15 + 0.7 * random.xy();
        deepest = deepest.max(size * random.z - place.distance(middle));
    }
    deepest * spacing
}
