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

@group(0) @binding(0) var btm_world_picture: texture_2d<f32>;
@group(0) @binding(1) var btm_depth_picture: texture_2d<f32>;
@group(0) @binding(2) var btm_sampler: sampler;
@group(0) @binding(3) var<uniform> btm_view: BtmView;
@group(0) @binding(4) var<uniform> btm_own: BtmOwn;

fn btm_world(at: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(btm_world_picture, btm_sampler, at / btm_view.size, 0.0).rgb;
}

fn btm_height(at: vec2<f32>) -> f32 {
    let p = clamp(floor(at * btm_view.scale), vec2<f32>(0.0), btm_view.size * btm_view.scale - 1.0);
    return textureLoad(btm_depth_picture, vec2<i32>(p + btm_own.corner), 0).r;
}

fn btm_setting(n: i32) -> i32 {
    if (n < 1 || n > 64) { return 0; }
    return btm_own.settings[(n - 1) / 4][(n - 1) % 4];
}
