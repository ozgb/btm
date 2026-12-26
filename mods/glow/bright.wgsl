// Step 1 of 5, into the picture "near": what gives light. That is shots, explosions, flames and
// nano particles, and the brightest places of units.
// The interface it is written for: ../../specs/client-lua.md, section 4.16. It has no import: btm adds the btm_ names.

// The setting, by its place in mod.json.
const THRESHOLD: i32 = 2;

fn shines(at: vec2<f32>) -> vec3<f32> {
    let kind = btm_kind(at);
    // What is half transparent has no kind of its own, and lies over one.
    let over = btm_over(at);
    let fire = kind == BTM_SHOT || kind == BTM_BLAST || over == BTM_FLAME || over == BTM_SPARK;
    // Sand or snow is bright too, and gives none.
    if (!fire && (kind == BTM_GROUND || kind == BTM_FEATURE)) { return vec3<f32>(0.0); }
    let day = btm_world(at);
    let top = max(day.r, max(day.g, day.b));
    let threshold = f32(btm_setting(THRESHOLD)) / 100.0;
    let light = smoothstep(select(threshold, 0.3, fire), 1.0, top + 0.001);
    // The square makes a colour purer. The picture is "wide", so what shines can be brighter than white.
    return day * day * light * select(1.0, 3.0, fire);
}

fn effect(at: vec2<f32>) -> vec3<f32> {
    // A pixel of "near" covers two by two places of the world, whose middles are half a place from its own: this is their mean.
    let off = vec2<f32>(0.5, -0.5);
    return (shines(at + off.xx) + shines(at + off.xy) + shines(at + off.yx) + shines(at + off.yy)) / 4.0;
}
