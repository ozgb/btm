// The prints of tracks and feet, pressed into the ground and so under everything that stands on it ("at": "ground").
// The interface it is written for: ../../specs/client-lua.md, section 4.16. btm adds the btm_ names, BtmCorner and BtmPoint.

const LAST: f32 = 40.0;                              // seconds
const TO_LIGHT: vec2<f32> = vec2<f32>(-0.7, -0.7);   // on the map, one pixel towards the light
const DARK: vec3<f32> = vec3<f32>(0.13, 0.10, 0.07);
const BRIGHT: vec3<f32> = vec3<f32>(1.0, 0.96, 0.88);

// Two triangles make a print. Each of its ends goes across the way that the unit looked there, so a piece of a track ends at the same
// two corners as the next one starts, and no gap shows in a curve.
fn corner(shape: i32, corner: i32) -> BtmCorner {
    let ends = btm_data(3 * shape);       // the middle of its start and of its end, on the map
    let size = btm_data(3 * shape + 1);   // the way the unit looked at each, how far it had gone at the start, and half the width
    let more = btm_data(3 * shape + 2);   // the time, how far the unit went, and 1 for a foot
    let right = corner == 1 || corner == 3 || corner == 4;
    let front = corner == 2 || corner == 4 || corner == 5;
    let look = select(size.x, size.y, front);
    let ahead = vec2<f32>(sin(look), cos(look));
    let aside = vec2<f32>(ahead.y, -ahead.x);
    let across = select(-size.w, size.w, right);
    let along = size.z + select(0.0, more.y, front);
    let point = select(ends.xy, ends.zw, front) + across * aside;
    var at = vec2<f32>(point.x, point.y - btm_map_height(point) / 2.0) - btm_view.camera;
    let left = 1.0 - (btm_view.time - more.x) / LAST;
    // An old one is put where nothing is drawn.
    if (left <= 0.0) { at = vec2<f32>(1e9); }
    // The track on the inside of a turn on the spot hardly moves, so many pieces lie on each other. Each is fainter there.
    let once = min(distance(ends.xy, ends.zw) / 4.0, 1.0);
    return BtmCorner(at, vec4<f32>(across, along, size.w, more.z), vec4<f32>(dot(TO_LIGHT, aside), dot(TO_LIGHT, ahead), min(left * 3.0, 1.0) * once, 0.0), vec4<f32>(0.0));
}

// How deep the ground is pressed, from 0 to 1, at a place of a print: so far across it from its middle, and along it.
fn pressed(at: vec2<f32>, wide: f32, foot: bool) -> f32 {
    if (foot) {
        // a sole with round corners, and the gap before its heel
        let sole = at / vec2<f32>(wide, 1.6 * wide);
        let gap = 1.0 - smoothstep(0.05, 0.25, abs(sole.y + 0.3));
        return (1.0 - smoothstep(0.5, 0.9, length(sole * sole))) * (1.0 - 0.7 * gap);
    }
    // the bars of the treads, 4 pixels from one to the next
    return (1.0 - smoothstep(0.65, 1.0, abs(at.x) / wide)) * (0.7 + 0.3 * cos(at.y * 6.2831853 / 4.0));
}

// Dark where it is deep, and bright on the edge that faces the light.
fn paint(p: BtmPoint) -> vec4<f32> {
    let deep = pressed(p.a.xy, p.a.z, p.a.w > 0.5);
    let edge = max(pressed(p.a.xy + p.b.xy, p.a.z, p.a.w > 0.5) - deep, 0.0);
    return vec4<f32>(mix(DARK, BRIGHT, edge / (edge + deep + 0.001)), 0.4 * (deep + edge) * p.b.z);
}
