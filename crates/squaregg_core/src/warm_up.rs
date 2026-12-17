//! When something is drawn in a new way, Bevy makes a pipeline for it and the browser compiles its
//! shaders, and the game stands still meanwhile. So everything that a round needs is drawn once while
//! the game loads, too small to be seen, instead of when the first round starts.

use bevy::{
    prelude::*,
    render::{render_resource::PipelineCache, MainWorld, RenderApp},
};

use crate::eggs::EggImages;

pub fn warm_up_plugin(app: &mut App) {
    app.init_resource::<PipelinesReady>()
        .add_systems(Startup, draw_once)
        .add_systems(
            Update,
            clear_away
                .run_if(any_with_component::<WarmUp>)
                // the board joins in once those have loaded
                .run_if(resource_exists::<EggImages>)
                .run_if(are_pipelines_ready),
        );

    if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
        render_app.add_systems(ExtractSchedule, update_pipelines_ready);
    }
}

/// Something that is only there for its pipeline, until all of those are ready.
#[derive(Component)]
#[require(Transform = Transform::from_scale(Vec3::ZERO))]
pub struct WarmUp;

/// Like in Bevy's example of a loading screen.
#[derive(Resource, Default)]
struct PipelinesReady(bool);

fn update_pipelines_ready(mut main_world: ResMut<MainWorld>, pipelines: Res<PipelineCache>) {
    if let Some(mut ready) = main_world.get_resource_mut::<PipelinesReady>() {
        ready.0 = pipelines.waiting_pipelines().next().is_none();
    }
}

/// It takes some frames until Bevy asks for all of them.
fn are_pipelines_ready(ready: Res<PipelinesReady>, mut frames: Local<u32>) -> bool {
    *frames = if ready.0 { *frames + 1 } else { 0 };
    *frames >= 5
}

fn draw_once(mut commands: Commands) {
    commands.spawn((WarmUp, Sprite::from_color(Color::WHITE, Vec2::ONE)));
    // Every size of text gets a texture of its own, and the letters are added to it. These are the
    // ones of the countdown, the clock and the score.
    for (size, text) in [(160., "123GO!"), (28., "Score: 0123456789")] {
        let font = TextFont::from_font_size(size);
        commands.spawn((WarmUp, Text2d::new(text), font));
    }
}

fn clear_away(mut commands: Commands, drawn: Query<Entity, With<WarmUp>>) {
    for entity in &drawn {
        commands.entity(entity).despawn();
    }
}
