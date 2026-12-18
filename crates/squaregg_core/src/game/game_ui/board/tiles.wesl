// The eggs on the board. All of them are one mesh, so that they are drawn at once instead of one
// after the other. It only changes when eggs pop, and everything that moves is worked out here.

import bevy_sprite_render::mesh2d::view_bindings::{view, globals};

// The eggs that are shaken as a hint.
struct Shake {
    // Left, bottom, right and top.
    area: vec4<f32>,
    start: f32,
    length: f32,
    padding: vec2<f32>,
}

struct Tiles {
    // Left, bottom, right and top of what everyone has selected.
    selections: array<vec4<f32>, 9>,
    // The cosine and sine of how far the screen is turned.
    upright: vec2<f32>,
    // The eggs that stick out are drawn by a second entity, in front of the others.
    raised: u32,
    padding: u32,
    shake: Shake,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> tiles: Tiles;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var sheet: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var sheet_sampler: sampler;

struct Vertex {
    // From the middle of the egg.
    @location(0) corner: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) middle: vec2<f32>,
    // How fast it flies away and since when, which is negative while it's still there. From -2 on it's an
    // egg that came from another place: how far away that was, and -2 minus when it leaves there. From
    // -FALLING on it falls into its place from a bit above it, and it's -FALLING minus when it starts.
    @location(3) flight: vec3<f32>,
}

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // Less while it begins to fall.
    @location(1) opacity: f32,
}

const SELECTED_SCALE: f32 = 1.27;
// How long an egg takes to another place.
const SLIDE: f32 = 0.45;
const GRAVITY: f32 = 2000.0;
// How much bigger a flying egg gets every second.
const GROWTH: f32 = 0.6;
// The clock starts again at 0 after this many seconds.
const CLOCK_WRAPS: f32 = 3600.0;

// Further away than an egg can slide.
const FALLING: f32 = 10000.0;
// How long an egg falls and from how high, and then it bounces where it lands. It's there after
// APPEARS, out of nothing.
const FALL: f32 = 0.3;
// Half of an egg, so that one that falls covers at most half of the one above it.
const FALL_HEIGHT: f32 = 24.0;
const APPEARS: f32 = 0.2;
const BOUNCE: f32 = 0.18;
const BOUNCE_HEIGHT: f32 = 4.0;
const PI: f32 = 3.14159265;

// An egg is rocked this far to the side, in radians.
const ROCK_ANGLE: f32 = 0.34;
const ROCK_SPEED: f32 = 17.0;
const ROCK_DAMPING: f32 = 2.5;
// The last egg of a hint starts almost this much later than the first one.
const ROCK_STAGGER: f32 = 0.25;
// A shake ends softly, also when it's cut short.
const ROCK_FADE: f32 = 0.15;

fn seconds_since(start: f32) -> f32 {
    let seconds = globals.time - start;
    return select(seconds, seconds + CLOCK_WRAPS, seconds < 0.0);
}

fn is_in(area: vec4<f32>, position: vec2<f32>) -> bool {
    return all(position >= area.xy) && all(position <= area.zw);
}

// How far an egg leans to the left now, in radians.
fn lean(middle: vec2<f32>) -> f32 {
    let shake = tiles.shake;
    let since = seconds_since(shake.start);
    if since > shake.length || !is_in(shake.area, middle) {
        return 0.0;
    }
    let way = middle - shake.area.xy;
    let size = shake.area.zw - shake.area.xy;
    let seconds = max(since - ROCK_STAGGER * (way.x + way.y) / (size.x + size.y), 0.0);
    let fade = min((shake.length - since) / ROCK_FADE, 1.0);
    return ROCK_ANGLE * fade * exp(-ROCK_DAMPING * seconds) * sin(ROCK_SPEED * seconds);
}

// By an angle with this cosine and sine.
fn rotate(v: vec2<f32>, by: vec2<f32>) -> vec2<f32> {
    return vec2(v.x * by.x - v.y * by.y, v.x * by.y + v.y * by.x);
}

// From a direction on the screen to one in the world.
fn turn(on_screen: vec2<f32>) -> vec2<f32> {
    return rotate(on_screen, tiles.upright);
}

@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    var out: VertexOutput;
    out.uv = vertex.uv;
    out.opacity = 1.0;
    let flies = vertex.flight.z >= 0.0;
    var scale = 1.0;
    var moved = vec2(0.0);
    var slid = vec2(0.0);
    var angle = 0.0;

    if flies {
        let seconds = seconds_since(vertex.flight.z);
        scale = 1.0 + GROWTH * seconds;
        moved = vertex.flight.xy * seconds - vec2(0.0, GRAVITY * seconds * seconds / 2.0);
    } else {
        for (var i = 0; i < 9; i++) {
            if is_in(tiles.selections[i], vertex.middle) {
                scale = SELECTED_SCALE;
            }
        }
        angle = lean(vertex.middle);
        if vertex.flight.z <= -FALLING {
            let fell = seconds_since(-FALLING - vertex.flight.z);
            // until then it isn't there yet
            if fell > CLOCK_WRAPS / 2.0 {
                out.position = vec4(0.0, 0.0, 0.0, 1.0);
                return out;
            }
            out.opacity = min(fell / APPEARS, 1.0);
            // faster and faster, and down on the screen whichever way it's turned
            let done = fell / FALL;
            var up = FALL_HEIGHT * (1.0 - done * done);
            if fell > FALL {
                up = select(0.0, BOUNCE_HEIGHT * sin(PI * (fell - FALL) / BOUNCE), fell < FALL + BOUNCE);
            }
            slid = turn(vec2(0.0, up));
        } else if vertex.flight.z <= -2.0 {
            let since = seconds_since(-2.0 - vertex.flight.z);
            // it seems to be very long ago until it leaves
            let left = select(1.0 - min(since / SLIDE, 1.0), 1.0, since > CLOCK_WRAPS / 2.0);
            slid = vertex.flight.xy * left * left * (3.0 - 2.0 * left);
        }
    }

    let slides = any(slid != vec2(0.0));
    if (flies || slides || scale > 1.0 || angle != 0.0) != (tiles.raised == 1u) {
        // every corner in the same place is nothing to draw
        out.position = vec4(0.0, 0.0, 0.0, 1.0);
        return out;
    }
    // it rocks on its bottom
    let bottom = vec2(0.0, -abs(vertex.corner.y));
    let corner = bottom + rotate(vertex.corner.xy - bottom, vec2(cos(angle), sin(angle)));
    let position = vertex.middle + slid + turn(corner * scale + moved);
    out.position = view.clip_from_world * vec4(position, 0.0, 1.0);
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let color = textureSample(sheet, sheet_sampler, in.uv);
    return vec4(color.rgb, color.a * in.opacity);
}
