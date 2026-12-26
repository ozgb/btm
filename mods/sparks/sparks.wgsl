// Sparks that fly off from each explosion, over the world's things and under the fog ("at": "world").
// The interface it is written for: ../../specs/client-lua.md, section 4.16. btm adds the btm_ names, BtmCorner and BtmPoint.

const EACH: i32 = 24;        // sparks of an explosion, as in main.lua
const FALL: f32 = 160.0;     // world pixels a second, each second

// Some number between 0 and 1, the same on every adapter.
fn random(a: u32, b: u32) -> f32 {
    var h = a * 374761393u + b * 668265263u;
    h = (h ^ (h >> 13u)) * 1274126177u;
    return f32((h ^ (h >> 16u)) & 0xffffu) / 65535.0;
}

// Where a spark is on the screen, some seconds after it flew off from this place of the map.
fn flown(start: vec3<f32>, speed: vec3<f32>, seconds: f32) -> vec2<f32> {
    let p = start + speed * seconds - vec3<f32>(0.0, FALL * seconds * seconds / 2.0, 0.0);
    return vec2<f32>(p.x, p.z - p.y / 2.0) - btm_view.camera;
}

// A spark is a thin quad from where it is to where it was a moment ago.
fn corner(shape: i32, corner: i32) -> BtmCorner {
    let blast = btm_data(shape / EACH);
    let seed = bitcast<u32>(blast.x) ^ bitcast<u32>(blast.z) ^ bitcast<u32>(blast.w);
    let spark = u32(shape % EACH) * 4u;
    let turn = random(seed, spark) * 6.2831853;
    let out = 15.0 + 60.0 * random(seed, spark + 1u);
    let speed = vec3<f32>(cos(turn) * out, 40.0 + 90.0 * random(seed, spark + 2u), sin(turn) * out);
    let age = btm_view.time - blast.w;
    let left = 1.0 - age / (0.5 + random(seed, spark + 3u));

    let tip = flown(blast.xyz, speed, age);
    let tail = flown(blast.xyz, speed, age - 0.05);
    let along = normalize(tip - tail + vec2<f32>(0.0, 0.001));
    let across = vec2<f32>(-along.y, along.x);
    let side = select(-1.0, 1.0, corner == 1 || corner == 3 || corner == 4);
    let front = corner == 2 || corner == 4 || corner == 5;
    var at = select(tail - along, tip + along, front) + across * side * 1.8;
    // One that has burnt out is put where nothing is drawn.
    if (left <= 0.0) { at = vec2<f32>(1e9); }
    return BtmCorner(at, vec4<f32>(side, select(0.0, 1.0, front), left, 0.0), vec4<f32>(0.0), vec4<f32>(0.0));
}

// Yellow at first, then orange and red, and thinner to its sides and its tail.
fn paint(p: BtmPoint) -> vec4<f32> {
    let heat = clamp(p.a.z, 0.0, 1.0);
    let colour = mix(vec3<f32>(0.75, 0.1, 0.0), vec3<f32>(1.0, 0.85, 0.3), heat);
    let solid = (1.0 - p.a.x * p.a.x) * p.a.y;
    return vec4<f32>(colour, solid * min(heat * 3.0, 1.0));
}
