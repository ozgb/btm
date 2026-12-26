// The sparks of explosions, over the units and under the fog ("at": "world"). Their light is added to the picture ("blend": "add").
// The interface it is written for: ../../specs/client-lua.md, section 4.16. btm adds the btm_ names, BtmCorner and BtmPoint.

const EACH: i32 = 24;        // sparks of an explosion, as in main.lua
const FALL: f32 = 120.0;     // world pixels a second, each second
const WIDE: f32 = 2.5;       // how far the light of one reaches, in world pixels

// A number from 0 to 1 that is always the same for these two.
fn random(a: u32, b: u32) -> f32 {
    var h = (a ^ (b * 2654435769u)) * 2246822519u;
    h = (h ^ (h >> 15u)) * 3266489917u;
    return f32((h ^ (h >> 16u)) & 65535u) / 65535.0;
}

// Where a spark is on the screen, some seconds after it flew off from this place of the map.
fn flown(start: vec3<f32>, speed: vec3<f32>, age: f32) -> vec2<f32> {
    let point = start + speed * age - vec3<f32>(0.0, FALL * age * age / 2.0, 0.0);
    return vec2<f32>(point.x, point.z - point.y / 2.0) - btm_view.camera;
}

// A spark is a streak from where it was a moment ago to where it is. The rect around it is its light's reach larger each way.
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
    let tail = flown(blast.xyz, speed, max(age - 0.1, 0.0));
    let long = distance(tip, tail);
    let along = (tip - tail + vec2<f32>(0.0, 0.001)) / (long + 0.001);
    let right = corner == 1 || corner == 3 || corner == 4;
    let front = corner == 2 || corner == 4 || corner == 5;
    let place = vec2<f32>(select(-WIDE, WIDE, right), select(-WIDE, long + WIDE, front));
    var at = tail + along * place.y + vec2<f32>(-along.y, along.x) * place.x;
    // One that has burnt out is put where nothing is drawn.
    if (left <= 0.0) { at = vec2<f32>(1e9); }
    return BtmCorner(at, vec4<f32>(place, long, left), vec4<f32>(0.0), vec4<f32>(0.0));
}

// Nearly white in the middle, orange around it, and redder and fainter as it burns out.
fn paint(p: BtmPoint) -> vec4<f32> {
    let from_streak = vec2<f32>(p.a.x, p.a.y - clamp(p.a.y, 0.0, p.a.z));
    let light = max(1.0 - length(from_streak) / WIDE, 0.0);
    let heat = clamp(p.a.w * 1.5, 0.0, 1.0);
    let colour = mix(vec3<f32>(1.0, 0.2 + 0.25 * heat, 0.03), vec3<f32>(1.0, 0.85, 0.45), light * heat);
    return vec4<f32>(colour, light * light * heat * (0.4 + 0.6 * clamp(p.a.y / max(p.a.z, 0.5), 0.0, 1.0)) * 1.5);
}
