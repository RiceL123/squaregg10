//! The icons on buttons. They are drawn from paths like the ones in an SVG file.

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use swash::zeno::{Cap, Join, Mask, Stroke, Style, Transform as PathTransform};

pub fn icons_plugin(app: &mut App) {
    app.init_resource::<IconImages>();
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Play,
    Pause,
    Back,
    Forward,
    Speed,
    Idea,
    Close,
    Undo,
    Restart,
}

/// How wide and high the paths are.
const SIZE: f32 = 24.;
const LINE_WIDTH: f32 = 2.4;
/// For screens with up to 4 pixels where others have one. The smaller ones are drawn as well, as that
/// is sharper than shrinking the big one.
const PIXELS: [u32; 3] = [96, 48, 24];

impl Icon {
    const ALL: [Self; 9] = [
        Self::Play,
        Self::Pause,
        Self::Back,
        Self::Forward,
        Self::Speed,
        Self::Idea,
        Self::Close,
        Self::Undo,
        Self::Restart,
    ];

    /// What is filled, and then what is drawn with a line.
    fn paths(self) -> (&'static str, &'static str) {
        match self {
            Self::Play => ("M7 4 L20 12 L7 20 Z", "M7.5 5 L19 12 L7.5 19 Z"),
            Self::Pause => ("M6 4 H10 V20 H6 Z M14 4 H18 V20 H14 Z", ""),
            Self::Back => ("M11.5 5 V19 L2 12 Z M21.5 5 V19 L12 12 Z", ""),
            Self::Forward => ("M12.5 5 L22 12 L12.5 19 Z M2.5 5 L12 12 L2.5 19 Z", ""),
            Self::Speed => (
                "M12 11.5 A2.2 2.2 0 1 1 11.99 11.5 Z",
                "M4.5 18.5 A9 9 0 1 1 19.5 18.5 M12 13.7 L16.2 9",
            ),
            Self::Idea => (
                "M12 2 A7 7 0 0 1 16 14.7 V17 H8 V14.7 A7 7 0 0 1 12 2 Z \
                 M8.5 18.5 H15.5 V20 H8.5 Z M10 21 H14 V22.5 H10 Z",
                "",
            ),
            Self::Close => ("", "M6 6 L18 18 M18 6 L6 18"),
            Self::Undo => (
                "",
                "M9 4.5 L4 9.5 L9 14.5 M4.5 9.5 H14.5 A5 5 0 0 1 14.5 19.5 H9",
            ),
            Self::Restart => ("", "M19 8 A8 8 0 1 0 20 12 M19.5 3 V8.5 H14"),
        }
    }

    /// How much of every pixel it covers.
    fn mask(self, pixels: u32) -> Vec<u8> {
        let (filled, line) = self.paths();
        let scale = pixels as f32 / SIZE;
        let draw = |path: &str, style: Style| {
            let transform = PathTransform::scale(scale, scale);
            let mut mask = Mask::new(path);
            mask.style(style).transform(Some(transform));
            mask.size(pixels, pixels).render().0
        };
        let mut stroke = Stroke::new(LINE_WIDTH);
        stroke.cap(Cap::Round).join(Join::Round);
        let (filled, line) = (draw(filled, Style::default()), draw(line, stroke.into()));
        filled
            .into_iter()
            .zip(line)
            .map(|(a, b)| a.max(b))
            .collect()
    }

    /// White, so that it can have any colour on the screen.
    fn image(self) -> Image {
        let masks = PIXELS.iter().flat_map(|pixels| self.mask(*pixels));
        let data = masks.flat_map(|covered| [255, 255, 255, covered]).collect();
        let size = Extent3d {
            width: PIXELS[0],
            height: PIXELS[0],
            depth_or_array_layers: 1,
        };
        let mut image = Image::new_uninit(
            size,
            TextureDimension::D2,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        );
        image.data = Some(data);
        image.texture_descriptor.mip_level_count = PIXELS.len() as u32;
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            mipmap_filter: ImageFilterMode::Linear,
            ..ImageSamplerDescriptor::linear()
        });
        image
    }
}

#[derive(Resource)]
pub struct IconImages([Handle<Image>; Icon::ALL.len()]);

impl FromWorld for IconImages {
    fn from_world(world: &mut World) -> Self {
        let mut images = world.resource_mut::<Assets<Image>>();
        Self(Icon::ALL.map(|icon| images.add(icon.image())))
    }
}

impl IconImages {
    pub fn get(&self, icon: Icon) -> Handle<Image> {
        self.0[icon as usize].clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_drawn_and_has_room_around_it() {
        for (index, icon) in Icon::ALL.into_iter().enumerate() {
            assert_eq!(icon as usize, index);
            for pixels in PIXELS {
                let mask = icon.mask(pixels);
                assert_eq!(mask.len(), (pixels * pixels) as usize);
                let covered = mask.iter().filter(|covered| **covered > 127).count();
                let part = covered as f32 / mask.len() as f32;
                assert!((0.1..0.7).contains(&part), "{icon:?}: {part}");

                let pixels = pixels as usize;
                let edge = (0..pixels).flat_map(|i| {
                    let last = pixels - 1;
                    [i, last * pixels + i, i * pixels, i * pixels + last]
                });
                assert!(edge.clone().all(|i| mask[i] == 0), "{icon:?} is cut off");
            }
        }
    }
}
