// Low evening light: a warm tint, mist that drifts over low ground, and glints on the water.
// The interface it is written for: ../../specs/client-lua.md, section 4.16. It has no import: btm adds the btm_ names.

// The settings, in the order of mod.json.
const STRENGTH: i32 = 1;
const MIST: i32 = 2;

// Some number between 0 and 1 for each whole place, the same on every adapter.
fn hash(p: vec2<f32>) -> f32 {
    let i = vec2<u32>(vec2<i32>(p));
    var h = i.x * 374761393u + i.y * 668265263u;
    h = (h ^ (h >> 13u)) * 1274126177u;
    return f32((h ^ (h >> 16u)) & 0xffffu) / 65535.0;
}

// Soft noise between 0 and 1, about 1 unit wide.
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let s = f * f * (3.0 - 2.0 * f);
    let top = mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), s.x);
    let bottom = mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), s.x);
    return mix(top, bottom, s.y);
}

fn effect(at: vec2<f32>) -> vec3<f32> {
    let day = btm_world(at);
    // What is black is unexplored, or past the map's edge.
    if (all(day == vec3<f32>(0.0))) { return day; }

    let strength = f32(btm_setting(STRENGTH)) / 100.0;
    let bright = dot(day, vec3<f32>(0.3, 0.59, 0.11));
    // The dark parts turn blue and the bright ones orange, and fire keeps its light.
    var dusk = day * mix(vec3<f32>(0.5, 0.5, 0.8), vec3<f32>(0.95, 0.68, 0.45), smoothstep(0.0, 0.7, bright));
    dusk = mix(dusk, day, smoothstep(0.9, 1.0, bright));

    let height = btm_height(at);
    // A place on the map, so that the mist and the glints stay where they are when the view moves.
    let place = btm_view.camera + at;
    if (height < btm_view.sea) {
        let wave = noise(place * vec2<f32>(0.1, 0.35) + vec2<f32>(btm_view.time * 0.5, btm_view.time * 0.2));
        dusk += vec3<f32>(0.9, 0.5, 0.25) * smoothstep(0.86, 1.0, wave) * 0.5;
    }
    let drift = noise(place / 90.0 - vec2<f32>(btm_view.time * 0.05, 0.0)) * 0.7 + noise(place / 30.0) * 0.3;
    let low = 1.0 - smoothstep(0.0, 70.0, height - btm_view.sea);
    let mist = f32(btm_setting(MIST)) / 100.0 * low * drift;
    dusk = mix(dusk, vec3<f32>(0.42, 0.4, 0.5), mist * 0.6);
    return mix(day, dusk, strength);
}
