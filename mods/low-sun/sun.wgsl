// A low sun: what faces it is bright, what turns away is in shade, and the hills throw long shadows.
// The interface it is written for: ../../specs/client-lua.md, section 4.16, version 1.1. It has no import: btm adds the btm_ names.

// The settings, in the order of mod.json.
const STRENGTH: i32 = 1;
const DIRECTION: i32 = 2;
const HEIGHT: i32 = 3;
const SHADOWS: i32 = 4;
const OUTLINES: i32 = 5;

const SHADE = vec3<f32>(0.50, 0.56, 0.74);
const SUNLIGHT = vec3<f32>(1.14, 1.02, 0.86);

// The way to the sun, in the map's axes: x to the right, y up, z down the map.
fn to_sun() -> vec3<f32> {
    let turn = radians(f32(btm_setting(DIRECTION)));
    let up = radians(f32(btm_setting(HEIGHT)));
    return vec3<f32>(sin(turn) * cos(up), sin(up), -cos(turn) * cos(up));
}

// How much of the sun gets past the hills to a point, 0 to 1. It goes from the point to the sun and looks how far above the ground it is.
fn past_hills(point: vec3<f32>, sun: vec3<f32>) -> f32 {
    let way = sun / length(sun.xz);
    var open = 1.0;
    for (var i = 1; i <= 12; i++) {
        // the steps grow, as an edge far off has a soft shadow
        let far = f32(i * (i + 4)) * 1.6;
        let p = point + way * far;
        // no ground is higher than 255
        if (open <= 0.0 || p.y > 255.0) { break; }
        open = min(open, 0.5 + (p.y + 3.0 - btm_map_height(p.xz)) / (4.0 + far * 0.12));
    }
    return smoothstep(0.0, 1.0, open);
}

// Whether a unit ends here: what is beside it is no part of it.
fn at_edge(at: vec2<f32>) -> bool {
    let d = 1.0 / btm_view.scale;
    return btm_kind(at) == BTM_UNIT
        && (btm_kind(at + vec2<f32>(d, 0.0)) != BTM_UNIT || btm_kind(at - vec2<f32>(d, 0.0)) != BTM_UNIT
            || btm_kind(at + vec2<f32>(0.0, d)) != BTM_UNIT || btm_kind(at - vec2<f32>(0.0, d)) != BTM_UNIT);
}

fn effect(at: vec2<f32>) -> vec3<f32> {
    let day = btm_world(at);
    let kind = btm_kind(at);
    // Nothing is known of the black, and shots, fire and the light that explosions throw are lights of their own.
    let over = btm_over(at);
    if (kind == BTM_BLACK || kind == BTM_SHOT || kind == BTM_BLAST || over == BTM_FLAME || over == BTM_LIGHT) { return day; }

    let sun = to_sun();
    var faces = btm_normal(at);
    var height = btm_height(at);
    // A feature that is a flat picture, such as a tree, faces the viewer: it gets the light of flat ground, or it would lie there as a dark sheet.
    if (kind == BTM_FEATURE && dot(faces, vec3<f32>(0.0, 0.8944, 0.4472)) > 0.9999) { faces = vec3<f32>(0.0, 1.0, 0.0); }
    if (kind == BTM_GROUND && height < btm_view.sea) {
        // the water is flat, whatever its bed is
        faces = vec3<f32>(0.0, 1.0, 0.0);
        height = btm_view.sea;
    }
    // The point of the map that shows here.
    let corner = btm_view.camera + at;
    let point = vec3<f32>(corner.x, height, corner.y + height / 2.0);

    // Flat ground in the open keeps its brightness.
    var light = clamp(dot(faces, sun) / sun.y, 0.0, 1.5);
    if (light > 0.0 && btm_setting(SHADOWS) > 0) { light *= mix(1.0, past_hills(point, sun), f32(btm_setting(SHADOWS)) / 100.0); }
    var lit = day * select(mix(SHADE, SUNLIGHT, light), mix(SUNLIGHT, SUNLIGHT * 1.35, (light - 1.0) * 2.0), light > 1.0);
    if (btm_setting(OUTLINES) == 1 && at_edge(at)) { lit *= 0.35; }

    // Where nothing of the player's sees the place, the picture stays gray, and the light on it faint.
    if (btm_sight(at) == 1) { lit = mix(day, vec3<f32>(dot(lit, vec3<f32>(1.0 / 3.0))), 0.5); }
    return mix(day, lit, f32(btm_setting(STRENGTH)) / 100.0);
}
