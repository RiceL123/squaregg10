//! The egg art. Every number on the board has its own egg, made from `egg.png`: the colour, and the
//! number itself, as that's far less to draw than a text on top of every egg.

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    text::DEFAULT_FONT_DATA,
};
use swash::{
    scale::{Render, ScaleContext, Source},
    FontRef,
};

use crate::menu::settings::GameConfig;

pub fn eggs_plugin(app: &mut App) {
    app.add_systems(Startup, load_egg)
        .add_systems(Update, paint_eggs.run_if(not(resource_exists::<EggImages>)));
}

pub const NUMBERS: i32 = 9;
const DEFAULT_NUMBER: i32 = 5;

const CELL: u32 = 192;
/// The height of a number's font, compared to the egg of a 5.
const NUMBER_SIZE: f32 = 0.455;
/// An egg is widest just below its middle.
const NUMBER_DOWN: f32 = 0.045;
/// Smaller copies for the GPU to pick from, as a tile is usually far smaller than a cell.
const MIP_LEVELS: u32 = 4;

#[derive(Resource)]
struct EggSource(Handle<Image>);

/// Exists once `egg.png` has loaded.
#[derive(Resource)]
pub struct EggImages {
    pub egg: Handle<Image>,
    /// The eggs for 1 to 9 side by side, so that the whole board draws from one texture.
    sheet: Handle<Image>,
    layout: Handle<TextureAtlasLayout>,
}

impl EggImages {
    pub fn image_node(&self, number: i32) -> ImageNode {
        ImageNode::from_atlas_image(self.sheet.clone(), self.atlas(number))
    }

    pub fn sheet(&self) -> Handle<Image> {
        self.sheet.clone()
    }

    /// The part of the sheet that a number's egg is in.
    pub fn uv(&self, number: i32) -> Rect {
        let width = 1. / NUMBERS as f32;
        let left = (number - 1) as f32 * width;
        Rect::new(left, 0., left + width, 1.)
    }

    fn atlas(&self, number: i32) -> TextureAtlas {
        TextureAtlas {
            layout: self.layout.clone(),
            index: (number - 1) as usize,
        }
    }
}

/// Bigger numbers are slightly bigger eggs: 10% either way from 5 to 1 and to 9.
pub fn relative_size(number: i32) -> f32 {
    1. + (number - DEFAULT_NUMBER) as f32 * 0.025
}

fn load_egg(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.insert_resource(EggSource(asset_server.load("egg.png")));
}

fn paint_eggs(
    mut commands: Commands,
    source: Res<EggSource>,
    config: Res<GameConfig>,
    mut images: ResMut<Assets<Image>>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
) {
    let egg = images.get(&source.0);
    let Some(sheet) = egg.and_then(|egg| paint_sheet(egg, config.tile_text_color)) else {
        return;
    };

    commands.insert_resource(EggImages {
        egg: source.0.clone(),
        sheet: images.add(sheet),
        layout: layouts.add(TextureAtlasLayout::from_grid(
            UVec2::splat(CELL),
            NUMBERS as u32,
            1,
            None,
            None,
        )),
    });
}

/// Only the colours that eggs really have: white at 1, cream, the original at 5, and brown at 9.
fn shade(color: Srgba, number: i32) -> Srgba {
    let mut hsla = Hsla::from(color);
    // the outline is white and grey, and stays like that
    let strength = (hsla.saturation / 0.4).min(1.);
    let t = (number - DEFAULT_NUMBER) as f32 / (NUMBERS - DEFAULT_NUMBER) as f32;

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

fn paint_sheet(egg: &Image, number_color: Color) -> Option<Image> {
    let egg = egg.convert(TextureFormat::Rgba8UnormSrgb)?;
    let egg = shrink(egg.data.as_ref()?, egg.size(), CELL);
    let cells: Vec<Vec<u8>> = (1..=NUMBERS)
        .map(|number| {
            let pixels = egg.chunks_exact(4).flat_map(|pixel| {
                let color = Srgba::from_u8_array([pixel[0], pixel[1], pixel[2], pixel[3]]);
                shade(color, number).to_u8_array()
            });
            let mut cell = pixels.collect();
            draw_number(&mut cell, number, number_color.to_srgba());
            cell
        })
        .collect();

    let mut data = Vec::new();
    for level in 0..MIP_LEVELS {
        let size = CELL >> level;
        let cells = cells
            .iter()
            .map(|cell| shrink(cell, UVec2::splat(CELL), size));
        let cells: Vec<_> = cells.collect();
        let row = size as usize * 4;
        for start in (0..size as usize).map(|y| y * row) {
            for cell in &cells {
                data.extend(&cell[start..start + row]);
            }
        }
    }

    let size = Extent3d {
        width: CELL * NUMBERS as u32,
        height: CELL,
        depth_or_array_layers: 1,
    };
    let mut sheet = Image::new_uninit(
        size,
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    sheet.data = Some(data);
    sheet.texture_descriptor.mip_level_count = MIP_LEVELS;
    sheet.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mipmap_filter: ImageFilterMode::Linear,
        ..ImageSamplerDescriptor::linear()
    });
    Some(sheet)
}

fn draw_number(cell: &mut Vec<u8>, number: i32, color: Srgba) -> Option<()> {
    let font = FontRef::from_index(DEFAULT_FONT_DATA, 0)?;
    let digit = char::from_digit(number as u32, 10)?;
    let mut context = ScaleContext::new();
    // the same size on every egg, also once those are drawn at their different sizes
    let size = CELL as f32 * NUMBER_SIZE / relative_size(number);
    let mut scaler = context.builder(font).size(size).build();
    let glyph = Render::new(&[Source::Outline]).render(&mut scaler, font.charmap().map(digit))?;

    let (width, height) = (glyph.placement.width, glyph.placement.height);
    let left = (CELL - width) / 2;
    let top = (CELL - height) / 2 + (CELL as f32 * NUMBER_DOWN) as u32;
    let color = color.to_u8_array();
    for (i, coverage) in glyph.data.iter().enumerate() {
        let (x, y) = (left + i as u32 % width, top + i as u32 / width);
        let pixel = ((y * CELL + x) * 4) as usize;
        for channel in 0..3 {
            let (under, over) = (cell[pixel + channel] as u32, color[channel] as u32);
            let coverage = *coverage as u32;
            cell[pixel + channel] = ((over * coverage + under * (255 - coverage)) / 255) as u8;
        }
    }
    Some(())
}

/// Scales RGBA pixels to a square, averaging the ones that end up in each new one.
fn shrink(data: &[u8], from: UVec2, size: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((size * size * 4) as usize);

    for y in 0..size {
        for x in 0..size {
            let (x0, x1) = (x * from.x / size, ((x + 1) * from.x).div_ceil(size));
            let (y0, y1) = (y * from.y / size, ((y + 1) * from.y).div_ceil(size));

            // weighted by alpha, or see-through pixels would darken the outline
            let mut color = Vec3::ZERO;
            let mut alpha = 0.;
            for source_y in y0..y1 {
                for source_x in x0..x1 {
                    let i = ((source_y * from.x + source_x) * 4) as usize;
                    let a = data[i + 3] as f32 / 255.;
                    color += a * Vec3::new(data[i] as f32, data[i + 1] as f32, data[i + 2] as f32);
                    alpha += a;
                }
            }

            let color = color / alpha.max(f32::EPSILON) / 255.;
            let coverage = alpha / ((x1 - x0) * (y1 - y0)) as f32;
            out.extend(Srgba::new(color.x, color.y, color.z, coverage).to_u8_array());
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_egg_has_its_number() {
        let pixels = [200, 150, 100, 255].repeat((CELL * CELL) as usize);
        let mut painted = Vec::new();
        for number in 1..=NUMBERS {
            let mut cell = pixels.clone();
            draw_number(&mut cell, number, Srgba::BLACK).unwrap();

            let black = cell.chunks_exact(4).filter(|p| p[..3] == [0, 0, 0]).count();
            assert!(black > 500, "{number} is hardly there");
            assert!(!painted.contains(&cell));
            painted.push(cell);
        }
    }
}
