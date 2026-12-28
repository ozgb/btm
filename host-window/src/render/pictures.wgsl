
// The pictures of the mod's own that its part has in "reads", in that order, and how each is read past its edge.
@group(0) @binding(32) var btm_picture_0: texture_2d<f32>;
@group(0) @binding(33) var btm_picture_1: texture_2d<f32>;
@group(0) @binding(34) var btm_picture_2: texture_2d<f32>;
@group(0) @binding(35) var btm_picture_3: texture_2d<f32>;
@group(0) @binding(36) var btm_picture_4: texture_2d<f32>;
@group(0) @binding(37) var btm_picture_5: texture_2d<f32>;
@group(0) @binding(38) var btm_picture_6: texture_2d<f32>;
@group(0) @binding(39) var btm_picture_7: texture_2d<f32>;
@group(0) @binding(40) var btm_sampler_0: sampler;
@group(0) @binding(41) var btm_sampler_1: sampler;
@group(0) @binding(42) var btm_sampler_2: sampler;
@group(0) @binding(43) var btm_sampler_3: sampler;
@group(0) @binding(44) var btm_sampler_4: sampler;
@group(0) @binding(45) var btm_sampler_5: sampler;
@group(0) @binding(46) var btm_sampler_6: sampler;
@group(0) @binding(47) var btm_sampler_7: sampler;

fn btm_picture_level(k: i32, at: vec2<f32>, level: f32) -> vec4<f32> {
    let p = at / btm_own.pictures[clamp(k, 0, 7)].xy;
    switch k {
        case 0: { return textureSampleLevel(btm_picture_0, btm_sampler_0, p, level); }
        case 1: { return textureSampleLevel(btm_picture_1, btm_sampler_1, p, level); }
        case 2: { return textureSampleLevel(btm_picture_2, btm_sampler_2, p, level); }
        case 3: { return textureSampleLevel(btm_picture_3, btm_sampler_3, p, level); }
        case 4: { return textureSampleLevel(btm_picture_4, btm_sampler_4, p, level); }
        case 5: { return textureSampleLevel(btm_picture_5, btm_sampler_5, p, level); }
        case 6: { return textureSampleLevel(btm_picture_6, btm_sampler_6, p, level); }
        case 7: { return textureSampleLevel(btm_picture_7, btm_sampler_7, p, level); }
        default: { return vec4<f32>(0.0); }
    }
}

fn btm_picture(k: i32, at: vec2<f32>) -> vec4<f32> {
    return btm_picture_level(k, at, 0.0);
}

fn btm_picture_size(k: i32) -> vec2<f32> {
    switch k {
        case 0: { return vec2<f32>(textureDimensions(btm_picture_0)); }
        case 1: { return vec2<f32>(textureDimensions(btm_picture_1)); }
        case 2: { return vec2<f32>(textureDimensions(btm_picture_2)); }
        case 3: { return vec2<f32>(textureDimensions(btm_picture_3)); }
        case 4: { return vec2<f32>(textureDimensions(btm_picture_4)); }
        case 5: { return vec2<f32>(textureDimensions(btm_picture_5)); }
        case 6: { return vec2<f32>(textureDimensions(btm_picture_6)); }
        case 7: { return vec2<f32>(textureDimensions(btm_picture_7)); }
        default: { return vec2<f32>(1.0); }
    }
}

fn btm_picture_pixel(k: i32, xy: vec2<i32>) -> vec4<f32> {
    let size = vec2<i32>(btm_picture_size(k));
    var p = clamp(xy, vec2<i32>(0), size - 1);
    if (btm_own.pictures[clamp(k, 0, 7)].z != 0.0) { p = (xy % size + size) % size; }
    switch k {
        case 0: { return textureLoad(btm_picture_0, p, 0); }
        case 1: { return textureLoad(btm_picture_1, p, 0); }
        case 2: { return textureLoad(btm_picture_2, p, 0); }
        case 3: { return textureLoad(btm_picture_3, p, 0); }
        case 4: { return textureLoad(btm_picture_4, p, 0); }
        case 5: { return textureLoad(btm_picture_5, p, 0); }
        case 6: { return textureLoad(btm_picture_6, p, 0); }
        case 7: { return textureLoad(btm_picture_7, p, 0); }
        default: { return vec4<f32>(0.0); }
    }
}
