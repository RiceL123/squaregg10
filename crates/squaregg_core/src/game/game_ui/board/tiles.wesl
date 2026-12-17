// The eggs on the board. All of them are one mesh, so that they are drawn at once instead of one
// after the other. It only changes when eggs pop, and everything that moves is worked out here.

import bevy_sprite_render::mesh2d::view_bindings::{view, globals};

struct Tiles {
    // Left, bottom, right and top of what everyone has selected.
    selections: array<vec4<f32>, 9>,
    // The cosine and sine of how far the screen is turned.
    upright: vec2<f32>,
    // The eggs that stick out are drawn by a second entity, in front of the others.
    raised: u32,
    padding: u32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> tiles: Tiles;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var sheet: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var sheet_sampler: sampler;

struct Vertex {
    // From the middle of the egg.
    @location(0) corner: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) middle: vec2<f32>,
    // How fast it flies away and since when, which is negative while it's still there.
    @location(3) flight: vec3<f32>,
}

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

const SELECTED_SCALE: f32 = 1.27;
const GRAVITY: f32 = 2000.0;
// How much bigger a flying egg gets every second.
const GROWTH: f32 = 0.6;
// The clock starts again at 0 after this many seconds.
const CLOCK_WRAPS: f32 = 3600.0;

// From a direction on the screen to one in the world.
fn turn(on_screen: vec2<f32>) -> vec2<f32> {
    let cosine = tiles.upright.x;
    let sine = tiles.upright.y;
    return vec2(
        on_screen.x * cosine - on_screen.y * sine,
        on_screen.x * sine + on_screen.y * cosine,
    );
}

@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    let flies = vertex.flight.z >= 0.0;
    var scale = 1.0;
    var moved = vec2(0.0);

    if flies {
        var seconds = globals.time - vertex.flight.z;
        if seconds < 0.0 {
            seconds += CLOCK_WRAPS;
        }
        scale = 1.0 + GROWTH * seconds;
        moved = vertex.flight.xy * seconds - vec2(0.0, GRAVITY * seconds * seconds / 2.0);
    } else {
        for (var i = 0; i < 9; i++) {
            let area = tiles.selections[i];
            if all(vertex.middle >= area.xy) && all(vertex.middle <= area.zw) {
                scale = SELECTED_SCALE;
            }
        }
    }

    var out: VertexOutput;
    out.uv = vertex.uv;
    if (flies || scale > 1.0) != (tiles.raised == 1u) {
        // every corner in the same place is nothing to draw
        out.position = vec4(0.0, 0.0, 0.0, 1.0);
        return out;
    }
    let position = vertex.middle + turn(vertex.corner.xy * scale + moved);
    out.position = view.clip_from_world * vec4(position, 0.0, 1.0);
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    return textureSample(sheet, sheet_sampler, in.uv);
}
