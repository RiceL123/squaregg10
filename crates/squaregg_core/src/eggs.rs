//! The egg art. Every number on the board has its own egg colour, made from `egg.png`.

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

pub fn eggs_plugin(app: &mut App) {
    app.add_systems(Startup, load_egg)
        .add_systems(Update, paint_eggs.run_if(not(resource_exists::<EggImages>)));
}

pub const NUMBERS: i32 = 9;
const DEFAULT_NUMBER: i32 = 5;

const CELL: u32 = 128;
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
    pub fn sprite(&self, number: i32, size: f32) -> Sprite {
        Sprite {
            custom_size: Some(Vec2::splat(size)),
            ..Sprite::from_atlas_image(self.sheet.clone(), self.atlas(number))
        }
    }

    pub fn image_node(&self, number: i32) -> ImageNode {
        ImageNode::from_atlas_image(self.sheet.clone(), self.atlas(number))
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
    mut images: ResMut<Assets<Image>>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
) {
    let Some(sheet) = images.get(&source.0).and_then(paint_sheet) else {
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

fn paint_sheet(egg: &Image) -> Option<Image> {
    let egg = egg.convert(TextureFormat::Rgba8UnormSrgb)?;
    let mut data = Vec::new();

    for level in 0..MIP_LEVELS {
        let cell = CELL >> level;
        let small = shrink(&egg, cell)?;
        for row in small.chunks(cell as usize) {
            for number in 1..=NUMBERS {
                for pixel in row {
                    data.extend(shade(*pixel, number).to_u8_array());
                }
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

/// Scales an RGBA image to a square, averaging the pixels that end up in each new one.
fn shrink(image: &Image, size: u32) -> Option<Vec<Srgba>> {
    let data = image.data.as_ref()?;
    let (width, height) = (image.width(), image.height());
    let mut out = Vec::with_capacity((size * size) as usize);

    for y in 0..size {
        for x in 0..size {
            let (x0, x1) = (x * width / size, ((x + 1) * width).div_ceil(size));
            let (y0, y1) = (y * height / size, ((y + 1) * height).div_ceil(size));

            // weighted by alpha, or see-through pixels would darken the outline
            let mut color = Vec3::ZERO;
            let mut alpha = 0.;
            for source_y in y0..y1 {
                for source_x in x0..x1 {
                    let i = ((source_y * width + source_x) * 4) as usize;
                    let a = data[i + 3] as f32 / 255.;
                    color += a * Vec3::new(data[i] as f32, data[i + 1] as f32, data[i + 2] as f32);
                    alpha += a;
                }
            }

            let color = color / alpha.max(f32::EPSILON) / 255.;
            let coverage = alpha / ((x1 - x0) * (y1 - y0)) as f32;
            out.push(Srgba::new(color.x, color.y, color.z, coverage));
        }
    }

    Some(out)
}
