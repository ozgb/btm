// The inputs of a mod's shader, version 1 (specs/client-lua.md, section 4.16). This goes after the mod's own text, so that the lines
// an error names are those of the mod's file.

struct BtmView {
    camera: vec2<f32>,
    size: vec2<f32>,
    time: f32,
    sea: f32,
    scale: f32,
    btm_pad: f32,
}

struct BtmOwn {
    // Where the pass's target starts, and the world in the depth picture, in their pixels.
    origin: vec2<f32>,
    corner: vec2<f32>,
    settings: array<vec4<i32>, 16>,
}

struct BtmSent {
    count: i32,
    values: array<vec4<f32>, 256>,
}

@group(0) @binding(0) var btm_world_picture: texture_2d<f32>;
@group(0) @binding(1) var btm_depth_picture: texture_2d<f32>;
@group(0) @binding(2) var btm_sampler: sampler;
@group(0) @binding(3) var<uniform> btm_view: BtmView;
@group(0) @binding(4) var<uniform> btm_own: BtmOwn;
@group(0) @binding(5) var<uniform> btm_sent: BtmSent;

fn btm_world(at: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(btm_world_picture, btm_sampler, at / btm_view.size, 0.0).rgb;
}

fn btm_height(at: vec2<f32>) -> f32 {
    let p = clamp(floor(at * btm_view.scale), vec2<f32>(0.0), btm_view.size * btm_view.scale - 1.0);
    return textureLoad(btm_depth_picture, vec2<i32>(p + btm_own.corner), 0).r;
}

fn btm_count() -> i32 {
    return btm_sent.count;
}

// The index stays inside the list even where it isn't used: a compiler for DX12 refuses a constant one that doesn't.
fn btm_data(i: i32) -> vec4<f32> {
    if (i < 0 || i >= btm_sent.count) { return vec4<f32>(0.0); }
    return btm_sent.values[clamp(i, 0, 255)];
}

fn btm_setting(n: i32) -> i32 {
    if (n < 1 || n > 64) { return 0; }
    let k = clamp(n - 1, 0, 63);
    return btm_own.settings[k / 4][k % 4];
}
