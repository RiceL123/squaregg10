// The eggs behind the menus. All of them are one mesh, and this moves them, so that the CPU has
// nothing to do with it.

import bevy_sprite_render::mesh2d::{
    functions as mesh_functions,
    vertex_input::Vertex,
    vertex_output::VertexOutput,
    view_bindings::globals,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var sheet: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var sheet_sampler: sampler;

// Darker than they are, so that the menu stands out.
const BRIGHTNESS: f32 = 0.214;

const WAVE_HEIGHT: f32 = 26.0;
const WAVE_LENGTH: f32 = 630.0;
// The clock starts again after an hour, so this and BOUNCE_EVERY have to fit into that.
const WAVE_SECONDS: f32 = 5.0;

const BOUNCE_HEIGHT: f32 = 48.0;
const BOUNCE_SECONDS: f32 = 0.9;
// Every egg bounces once in this time, at a random moment.
const BOUNCE_EVERY: f32 = 5.0;

const TAU: f32 = 6.2831853;

fn random(a: f32, b: f32) -> f32 {
    return fract(sin(a * 12.9898 + b * 78.233) * 43758.547);
}

// A high bounce and then a lower one, as `progress` goes from 0 to 1.
fn bounce_height(progress: f32) -> f32 {
    let first = clamp(progress / 0.65, 0.0, 1.0);
    let second = clamp((progress - 0.65) / 0.35, 0.0, 1.0);
    return 4.0 * first * (1.0 - first) + 1.2 * second * (1.0 - second);
}

@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    // Where the egg is when nothing moves it, and a number that is different for every egg.
    let rest = vertex.color.xy;
    let seed = vertex.color.z;

    let turns = globals.time / BOUNCE_EVERY + seed;
    let start = random(floor(turns), seed) * (1.0 - BOUNCE_SECONDS / BOUNCE_EVERY);
    let height = bounce_height((fract(turns) - start) * BOUNCE_EVERY / BOUNCE_SECONDS);

    // the eggs lean along with the slope they are on, and stretch while they are in the air
    let phase = TAU * (rest.x / WAVE_LENGTH - globals.time / WAVE_SECONDS);
    let lean = 0.25 * cos(phase);
    let corner = vertex.position.xy * vec2(1.0 - 0.1 * height, 1.0 + 0.1 * height);
    let turned = vec2(
        corner.x * cos(lean) - corner.y * sin(lean),
        corner.x * sin(lean) + corner.y * cos(lean),
    );
    let up = WAVE_HEIGHT * sin(phase) + BOUNCE_HEIGHT * height;
    let position = rest + turned + vec2(0.0, up);

    var out: VertexOutput;
    out.world_position = mesh_functions::mesh2d_position_local_to_world(
        mesh_functions::get_world_from_local(vertex.instance_index),
        vec4(position, 0.0, 1.0),
    );
    out.position = mesh_functions::mesh2d_position_world_to_clip(out.world_position);
    out.uv = vertex.uv;
    out.instance_index = vertex.instance_index;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let color = textureSample(sheet, sheet_sampler, in.uv);
    return vec4(color.rgb * BRIGHTNESS, color.a);
}
