//! Draws straight to the screen. Bevy's own way to draw in 2D goes through a texture as big as the
//! screen, which effects like bloom need, and copies it to the screen at the end. The game has no
//! such effects, and on a dense screen the copy takes a good part of the graphics chip's time.
//!
//! Nothing in the game uses `AlphaMode2d::Mask`, so that isn't drawn here.
//!
//! Only for browsers: the screen of a desktop can have another format than what Bevy draws in.

use bevy::{
    core_pipeline::core_2d::{Opaque2d, Transparent2d},
    ecs::schedule::ScheduleLabel,
    prelude::*,
    render::{
        camera::CameraRenderGraph,
        render_phase::{ViewBinnedRenderPhases, ViewSortedRenderPhases},
        render_resource::{RenderPassDescriptor, StoreOp},
        renderer::{RenderContext, ViewQuery},
        view::{ExtractedView, ViewDepthStencilTexture, ViewTarget},
        RenderApp,
    },
    ui_render::{TransparentUi, UiCameraView},
};

pub fn straight_to_screen_plugin(app: &mut App) {
    if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
        render_app.add_systems(StraightToScreen, (draw_world, draw_ui).chain());
    }
}

/// What to draw for a camera, in place of Bevy's `Core2d`.
#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct StraightToScreen;

/// For the camera.
pub fn render_graph() -> CameraRenderGraph {
    CameraRenderGraph::new(StraightToScreen)
}

fn draw_world(
    world: &World,
    view: ViewQuery<(&ExtractedView, &ViewTarget, &ViewDepthStencilTexture)>,
    opaque: Res<ViewBinnedRenderPhases<Opaque2d>>,
    transparent: Res<ViewSortedRenderPhases<Transparent2d>>,
    clear_color: Res<ClearColor>,
    mut context: RenderContext,
) {
    let entity = view.entity();
    let (view, target, depth) = view.into_inner();
    let (Some(opaque), Some(transparent), Some(screen)) = (
        opaque.get(&view.retained_view_entity),
        transparent.get(&view.retained_view_entity),
        target.out_texture_color_attachment(Some(clear_color.to_linear())),
    ) else {
        return;
    };

    let mut pass = context.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("world"),
        color_attachments: &[Some(screen)],
        // nothing needs it after this
        depth_stencil_attachment: Some(depth.get_attachment(StoreOp::Discard)),
        ..default()
    });
    for drawn in [
        opaque.render(&mut pass, world, entity),
        transparent.render(&mut pass, world, entity),
    ] {
        if let Err(error) = drawn {
            error!("Couldn't draw the world: {error:?}");
        }
    }
}

fn draw_ui(
    world: &World,
    view: ViewQuery<(&UiCameraView, &ViewTarget)>,
    ui_views: Query<&ExtractedView>,
    ui: Res<ViewSortedRenderPhases<TransparentUi>>,
    mut context: RenderContext,
) {
    let (UiCameraView(entity), target) = view.into_inner();
    let phase = ui_views
        .get(*entity)
        .ok()
        .and_then(|view| ui.get(&view.retained_view_entity))
        // a pass without anything in it would still cost time
        .filter(|phase| !phase.items.is_empty());
    let (Some(phase), Some(screen)) = (phase, target.out_texture_color_attachment(None)) else {
        return;
    };

    let mut pass = context.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("ui"),
        color_attachments: &[Some(screen)],
        ..default()
    });
    if let Err(error) = phase.render(&mut pass, world, *entity) {
        error!("Couldn't draw the UI: {error:?}");
    }
}
