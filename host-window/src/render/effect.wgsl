// What a shader with `fn effect` has besides inputs.wgsl, which it goes after: what the script sent.

struct BtmSent {
    count: i32,
    values: array<vec4<f32>, 256>,
}

@group(0) @binding(5) var<uniform> btm_sent: BtmSent;

fn btm_count() -> i32 {
    return btm_sent.count;
}

// The index stays inside the list even where it isn't used: a compiler for DX12 refuses a constant one that doesn't.
fn btm_data(i: i32) -> vec4<f32> {
    if (i < 0 || i >= btm_sent.count) { return vec4<f32>(0.0); }
    return btm_sent.values[clamp(i, 0, 255)];
}
