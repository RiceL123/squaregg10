//! Keeps the letters from filling up the memory.
//!
//! Bevy draws the letters of every size of text into a texture of their own, and never throws one
//! away. The UI shrinks along with a small window, so every width that it ever had would add some more,
//! of a megabyte each.

use bevy::{
    prelude::*,
    text::{FontAtlasSet, FontHinting},
};

pub fn letters_plugin(app: &mut App) {
    app.add_systems(
        Update,
        start_over.run_if(|letters: Res<FontAtlasSet>| letters.len() > MOST_SIZES),
    );
}

/// More than there are while the window stays the same, and a lot more than are on the screen at once.
const MOST_SIZES: usize = 40;

/// The ones that are still needed are drawn again in the same frame.
fn start_over(mut letters: ResMut<FontAtlasSet>, mut texts: Query<&mut FontHinting>) {
    letters.clear();
    // every text has this, and it's what makes Bevy place its letters again without measuring them
    texts.iter_mut().for_each(|mut text| text.set_changed());
}

#[cfg(test)]
mod tests {
    use bevy::text::{FontAtlasKey, FontSmoothing};

    use super::*;

    #[derive(Resource, Default)]
    struct PlacedAgain(usize);

    #[test]
    fn letters_are_thrown_away_when_there_are_too_many() {
        let mut app = App::new();
        app.init_resource::<FontAtlasSet>()
            .init_resource::<PlacedAgain>()
            .add_plugins(letters_plugin)
            .add_systems(
                PostUpdate,
                |texts: Query<(), Changed<FontHinting>>, mut placed: ResMut<PlacedAgain>| {
                    placed.0 = texts.iter().count();
                },
            );
        app.world_mut().spawn(FontHinting::default());
        let add_sizes = |app: &mut App, sizes: std::ops::Range<usize>| {
            let mut letters = app.world_mut().resource_mut::<FontAtlasSet>();
            for size in sizes {
                let key = FontAtlasKey {
                    id: 0,
                    index: 0,
                    font_size_bits: (size as f32).to_bits(),
                    variations_hash: 0,
                    hinting: FontHinting::default(),
                    font_smoothing: FontSmoothing::default(),
                };
                letters.insert(key, Vec::new());
            }
            app.update();
            let sizes = app.world().resource::<FontAtlasSet>().len();
            (sizes, app.world().resource::<PlacedAgain>().0)
        };

        add_sizes(&mut app, 0..1);
        assert_eq!(add_sizes(&mut app, 1..MOST_SIZES), (MOST_SIZES, 0));
        assert_eq!(add_sizes(&mut app, MOST_SIZES..MOST_SIZES + 1), (0, 1));
    }
}
