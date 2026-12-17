//! The egg art. Every number on the board has its own egg, made from `egg.png`: the colour, and the
//! number itself, as that's far less to draw than a text on top of every egg. When the player
//! chooses another skin they are painted again, in the same image.

use std::{ops::Range, time::Duration};

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    platform::time::Instant,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages},
    text::DEFAULT_FONT_DATA,
};
use swash::{
    scale::{Render, ScaleContext, Source},
    FontRef,
};

use crate::{
    skin_choice::{Look, SkinChoice},
    skins::{Pixel, SKINS},
};

pub fn eggs_plugin(app: &mut App) {
    app.add_systems(Startup, load_egg).add_systems(
        Update,
        (
            start_painting
                .run_if(resource_changed::<SkinChoice>.or_else(not(resource_exists::<EggImages>))),
            paint_eggs.run_if(resource_exists::<Painting>),
        )
            .chain()
            .in_set(PaintEggs),
    );
}

#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct PaintEggs;

pub const NUMBERS: i32 = 9;
const DEFAULT_NUMBER: i32 = 5;

const CELL: u32 = 192;
/// The height of a number's font, compared to the egg of a 5.
const NUMBER_SIZE: f32 = 0.455;
/// An egg is widest just below its middle.
const NUMBER_DOWN: f32 = 0.045;
/// Smaller copies for the GPU to pick from, as a tile is usually far smaller than a cell.
const MIP_LEVELS: u32 = 4;

/// How long painting may take in a frame, after which it goes on in the next one.
pub const PAINT_TIME: Duration = Duration::from_millis(5);

#[derive(Resource)]
pub struct EggSource {
    egg: Handle<Image>,
    /// The egg as big as a cell, once it has loaded.
    pixels: Vec<u8>,
    /// And as big as it is in the samples.
    small: Vec<u8>,
}

/// Exists once `egg.png` has loaded.
#[derive(Resource)]
pub struct EggImages {
    /// An egg without a number.
    pub egg: Handle<Image>,
    /// The eggs for 1 to 9 side by side, so that the whole board draws from one texture.
    sheet: Handle<Image>,
    layout: Handle<TextureAtlasLayout>,
}

/// An egg at every size from the biggest to the smallest.
pub type Egg = Vec<Vec<u8>>;

/// The eggs that have been painted so far, until all of them are shown at once.
#[derive(Resource)]
struct Painting {
    look: Look,
    eggs: Vec<Egg>,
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

/// Materials go on using the old sheet until they change too. The new one is on the graphics card by
/// the next frame, so this has to run before it's painted, when it has changed in the frame before.
pub fn use_new_sheet<M: Asset>(mut materials: ResMut<Assets<M>>) {
    // this counts as changing all of them
    materials.iter_mut().for_each(drop);
}

/// Bigger numbers are slightly bigger eggs: 10% either way from 5 to 1 and to 9.
pub fn relative_size(number: i32) -> f32 {
    1. + (number - DEFAULT_NUMBER) as f32 * 0.025
}

fn load_egg(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.insert_resource(EggSource {
        egg: asset_server.load("egg.png"),
        pixels: Vec::new(),
        small: Vec::new(),
    });
}

fn start_painting(
    mut commands: Commands,
    mut source: ResMut<EggSource>,
    choice: Res<SkinChoice>,
    images: Res<Assets<Image>>,
) {
    if source.pixels.is_empty() {
        let egg = images.get(&source.egg);
        let egg = egg.and_then(|egg| egg.convert(TextureFormat::Rgba8UnormSrgb));
        let Some((pixels, size)) = egg.and_then(|egg| Some((egg.data.clone()?, egg.size()))) else {
            return;
        };
        source.pixels = shrink(&pixels, size, CELL);
        source.small = shrink(&pixels, size, SAMPLE_CELL);
    }
    commands.insert_resource(Painting {
        look: choice.look(),
        eggs: Vec::new(),
    });
}

fn paint_eggs(
    mut commands: Commands,
    source: Res<EggSource>,
    mut painting: ResMut<Painting>,
    shown: Option<ResMut<EggImages>>,
    mut images: ResMut<Assets<Image>>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
) {
    // the last one is without a number, and the natural one of those is there already
    let is_natural = painting.look.id() == SKINS[0].id;
    let count = NUMBERS + !is_natural as i32;
    let start = Instant::now();
    while painting.eggs.len() < count as usize {
        // the game waits for the first ones, so those are painted without a break
        if shown.is_some() && start.elapsed() > PAINT_TIME {
            return;
        }
        let number = painting.eggs.len() as i32 + 1;
        let egg = match number <= NUMBERS {
            true => paint_egg(&source.pixels, CELL, painting.look, number, true),
            false => paint_egg(&source.pixels, CELL, painting.look, DEFAULT_NUMBER, false),
        };
        painting.eggs.push(scale_down(&egg, CELL, MIP_LEVELS));
    }
    commands.remove_resource::<Painting>();

    let without_number = painting.eggs.split_off(NUMBERS as usize);
    let egg = match is_natural {
        true => source.egg.clone(),
        false => images.add(side_by_side(&without_number, CELL, 0..CELL)),
    };
    let sheet = side_by_side(&painting.eggs, CELL, 0..CELL);
    if let Some(mut shown) = shown {
        let _ = images.insert(&shown.sheet, sheet);
        shown.egg = egg;
        return;
    }
    commands.insert_resource(EggImages {
        egg,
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

/// The eggs that are in a sample of a skin, which is one small picture.
pub const SAMPLE: [i32; 5] = [1, 3, 5, 7, 9];
const SAMPLE_CELL: u32 = 96;
/// An egg is narrower than it is high.
const SAMPLE_CROP: Range<u32> = 8..88;
/// The width of the picture, divided by its height.
pub const SAMPLE_ASPECT: f32 =
    (SAMPLE.len() as u32 * (SAMPLE_CROP.end - SAMPLE_CROP.start)) as f32 / SAMPLE_CELL as f32;

impl EggSource {
    pub fn paint_for_sample(&self, look: Look, number: i32) -> Egg {
        let egg = paint_egg(&self.small, SAMPLE_CELL, look, number, true);
        scale_down(&egg, SAMPLE_CELL, 3)
    }
}

pub fn sample_image(eggs: &[Egg]) -> Image {
    side_by_side(eggs, SAMPLE_CELL, SAMPLE_CROP)
}

/// `egg` has `size` pixels on each side.
fn paint_egg(egg: &[u8], size: u32, look: Look, number: i32, with_number: bool) -> Vec<u8> {
    let (mut painted, number_color) = match look {
        Look::BuiltIn(skin) => (
            paint_shell(egg, size, number, skin.paint),
            skin.number_color,
        ),
        Look::Own(own) => {
            let own = own.egg(number);
            let painted = paint_shell(egg, size, number, |pixel| own.paint(pixel));
            (painted, own.number_color)
        }
    };
    if with_number {
        draw_number(&mut painted, size, number, number_color);
    }
    painted
}

fn paint_shell(egg: &[u8], size: u32, number: i32, paint: impl Fn(Pixel) -> Srgba) -> Vec<u8> {
    let pixels = egg.chunks_exact(4).enumerate().flat_map(|(i, pixel)| {
        // around the egg
        if pixel[3] == 0 {
            return [0; 4];
        }
        let place = UVec2::new(i as u32 % size, i as u32 / size).as_vec2() + 0.5;
        let pixel = Pixel {
            number,
            position: (place / size as f32 * 2. - 1.) * Vec2::new(1., -1.),
            color: Srgba::from_u8_array([pixel[0], pixel[1], pixel[2], pixel[3]]),
        };
        paint(pixel).to_u8_array()
    });
    pixels.collect()
}

fn scale_down(egg: &[u8], size: u32, levels: u32) -> Egg {
    (0..levels)
        .map(|level| shrink(egg, UVec2::splat(size), size >> level))
        .collect()
}

/// `size` is the height of the eggs, and `crop` is the part of their width to use.
fn side_by_side(eggs: &[Egg], size: u32, crop: Range<u32>) -> Image {
    let levels = eggs.first().map_or(0, Vec::len);
    let mut data = Vec::new();
    for level in 0..levels {
        let row = (size as usize >> level) * 4;
        let part = [crop.start, crop.end].map(|x| (x as usize >> level) * 4);
        for start in (0..size as usize >> level).map(|y| y * row) {
            for egg in eggs {
                data.extend(&egg[level][start + part[0]..start + part[1]]);
            }
        }
    }

    let size = Extent3d {
        width: (crop.end - crop.start) * eggs.len() as u32,
        height: size,
        depth_or_array_layers: 1,
    };
    let mut image = Image::new_uninit(
        size,
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = levels as u32;
    // If Bevy could copy to it, it would replace only the biggest size when the eggs are painted
    // again. Like this it makes a new texture.
    image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mipmap_filter: ImageFilterMode::Linear,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

fn draw_number(cell: &mut [u8], cell_size: u32, number: i32, color: Srgba) -> Option<()> {
    let font = FontRef::from_index(DEFAULT_FONT_DATA, 0)?;
    let digit = char::from_digit(number as u32, 10)?;
    let mut context = ScaleContext::new();
    // the same size on every egg, also once those are drawn at their different sizes
    let size = cell_size as f32 * NUMBER_SIZE / relative_size(number);
    let mut scaler = context.builder(font).size(size).build();
    let glyph = Render::new(&[Source::Outline]).render(&mut scaler, font.charmap().map(digit))?;

    let (width, height) = (glyph.placement.width, glyph.placement.height);
    let left = (cell_size - width) / 2;
    let top = (cell_size - height) / 2 + (cell_size as f32 * NUMBER_DOWN) as u32;
    let color = color.to_u8_array();
    for (i, coverage) in glyph.data.iter().enumerate() {
        let (x, y) = (left + i as u32 % width, top + i as u32 / width);
        let pixel = ((y * cell_size + x) * 4) as usize;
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
            draw_number(&mut cell, CELL, number, Srgba::BLACK).unwrap();

            let black = cell.chunks_exact(4).filter(|p| p[..3] == [0, 0, 0]).count();
            assert!(black > 500, "{number} is hardly there");
            assert!(!painted.contains(&cell));
            painted.push(cell);
        }
    }
}
