// The prints of tracks and feet, on the ground and so under everything that stands on it ("at": "ground").
// The interface it is written for: ../../specs/client-lua.md, section 4.16. btm adds the btm_ names, BtmCorner and BtmPoint.

const LAST: f32 = 40.0;      // seconds
const LONG: f32 = 3.0;       // half of a print, in world pixels

// Two triangles make a print. Each has the two values of its row: the place and the time it was made at, and then the way that the unit
// went and how wide it is.
fn corner(shape: i32, corner: i32) -> BtmCorner {
    let place = btm_data(2 * shape);
    let unit = btm_data(2 * shape + 1);
    let right = corner == 1 || corner == 3 || corner == 4;
    let front = corner == 2 || corner == 4 || corner == 5;
    let side = vec2<f32>(select(-1.0, 1.0, right), select(-1.0, 1.0, front));
    let on_map = place.xz + side.x * unit.z * vec2<f32>(-unit.y, unit.x) + side.y * LONG * unit.xy;
    let left = 1.0 - (btm_view.time - place.w) / LAST;
    return BtmCorner(vec2<f32>(on_map.x, on_map.y - place.y / 2.0) - btm_view.camera, vec4<f32>(side, left, 0.0), vec4<f32>(0.0), vec4<f32>(0.0));
}

// Dark on both sides of the middle, softer at the ends, and fainter with its age.
fn paint(p: BtmPoint) -> vec4<f32> {
    let from_middle = abs(p.a.x);
    let track = smoothstep(0.45, 0.6, from_middle) * (1.0 - smoothstep(0.85, 1.0, from_middle));
    let along = 1.0 - smoothstep(0.4, 1.0, abs(p.a.y));
    return vec4<f32>(0.07, 0.05, 0.03, 0.5 * track * along * clamp(p.a.z, 0.0, 1.0));
}
