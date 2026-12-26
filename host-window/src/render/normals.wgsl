// How a direction of length 1 is kept in two numbers from 0 to 1: the sphere is folded onto a square, with straight up in its middle.
// Both the frame's shaders and those of mods have this, so its names are of the ones that a mod's must not take.

fn btm_folded(n: vec3<f32>) -> vec2<f32> {
    let p = n.xz / (abs(n.x) + abs(n.y) + abs(n.z));
    let side = select(vec2<f32>(-1.0), vec2<f32>(1.0), p >= vec2<f32>(0.0));
    // with 10 bits a whole number is at each end and in the middle, so that straight up stays that
    return (select((1.0 - abs(p.yx)) * side, p, n.y >= 0.0) * 511.0 + 511.0) / 1023.0;
}

fn btm_unfolded(kept: vec2<f32>) -> vec3<f32> {
    let p = (round(kept * 1023.0) - 511.0) / 511.0;
    let y = 1.0 - abs(p.x) - abs(p.y);
    let q = p - select(vec2<f32>(-1.0), vec2<f32>(1.0), p >= vec2<f32>(0.0)) * max(-y, 0.0);
    return normalize(vec3<f32>(q.x, y, q.y));
}
