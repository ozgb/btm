// What a shader with `fn corner` and `fn paint` has besides inputs.wgsl, which it goes after: what the script sent, and what the two
// functions take and give.

struct BtmCorner {
    at: vec2<f32>,
    a: vec4<f32>,
    b: vec4<f32>,
    c: vec4<f32>,
}

struct BtmPoint {
    at: vec2<f32>,
    shape: i32,
    a: vec4<f32>,
    b: vec4<f32>,
    c: vec4<f32>,
}

struct BtmSolid {
    colour: vec4<f32>,
    height: f32,
    normal: vec3<f32>,
}

struct BtmSent {
    count: i32,
    shapes: i32,
    values: array<vec4<f32>>,
}

@group(0) @binding(5) var<storage, read> btm_sent: BtmSent;

fn btm_count() -> i32 {
    return btm_sent.count;
}

fn btm_shapes() -> i32 {
    return btm_sent.shapes;
}

fn btm_data(i: i32) -> vec4<f32> {
    if (i < 0 || i >= btm_sent.count) { return vec4<f32>(0.0); }
    return btm_sent.values[i];
}
