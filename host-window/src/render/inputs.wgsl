// The inputs of a mod's shader, version 1.3 (specs/client-lua.md, section 4.16). This goes after the mod's own text, so that the lines
// an error names are those of the mod's file. normals.wgsl and pictures.wgsl go after this.

// What btm_kind gives.
const BTM_BLACK: i32 = 0;
const BTM_GROUND: i32 = 1;
const BTM_UNIT: i32 = 2;
const BTM_FEATURE: i32 = 3;
const BTM_SHOT: i32 = 4;
const BTM_BLAST: i32 = 5;
const BTM_WRECK: i32 = 6;
const BTM_MOD: i32 = 7;

// What btm_over gives. 0 is nothing.
const BTM_SHADOW: i32 = 1;
const BTM_SMOKE: i32 = 2;
const BTM_FLAME: i32 = 3;
const BTM_SPARK: i32 = 4;
const BTM_FOAM: i32 = 5;
const BTM_LIGHT: i32 = 6;
const BTM_GHOST: i32 = 7;

struct BtmView {
    camera: vec2<f32>,
    size: vec2<f32>,
    time: f32,
    sea: f32,
    scale: f32,
    btm_pad: f32,
}

struct BtmOwn {
    // Where the world starts in the pass's target and in the depth picture, in their pixels.
    origin: vec2<f32>,
    corner: vec2<f32>,
    // The target's pixels for each world pixel, each way.
    fine: vec2<f32>,
    // How many places it is wide and high.
    extent: vec2<f32>,
    settings: array<vec4<i32>, 16>,
    // The same of the pictures that it reads, and 1 for one that goes on from its other side past the edge.
    pictures: array<vec4<f32>, 8>,
}

struct BtmMap {
    // In pixels of the map.
    size: vec2<f32>,
    btm_pad: vec2<f32>,
    colours: array<vec4<f32>, 256>,
}

@group(0) @binding(0) var btm_world_picture: texture_2d<f32>;
@group(0) @binding(1) var btm_depth_picture: texture_2d<f32>;
@group(0) @binding(2) var btm_sampler: sampler;
@group(0) @binding(3) var<uniform> btm_view: BtmView;
@group(0) @binding(4) var<uniform> btm_own: BtmOwn;
// As faces.wgsl draws it: which way what shows faces, what it is, and whether the fog is gray there.
@group(0) @binding(6) var btm_face_picture: texture_2d<f32>;
@group(0) @binding(7) var btm_ground_picture: texture_2d<f32>;
// The map: a height for each cell, a tile for each 32 pixels, the tiles, and the colours of theirs.
@group(0) @binding(8) var btm_cells: texture_2d<f32>;
@group(0) @binding(9) var btm_tile_map: texture_2d<u32>;
@group(0) @binding(10) var btm_tiles: texture_2d<u32>;
@group(0) @binding(11) var<uniform> btm_map: BtmMap;
// The number of the unit that shows, in two bytes, and what lies over what shows.
@group(0) @binding(12) var btm_unit_picture: texture_2d<f32>;

fn btm_world(at: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(btm_world_picture, btm_sampler, at / btm_view.size, 0.0).rgb;
}

// A place's pixel in the pictures that are as large as the frame.
fn btm_pixel(at: vec2<f32>) -> vec2<i32> {
    let p = clamp(floor(at * btm_view.scale), vec2<f32>(0.0), btm_view.size * btm_view.scale - 1.0);
    return vec2<i32>(p + btm_own.corner);
}

fn btm_height(at: vec2<f32>) -> f32 {
    return textureLoad(btm_depth_picture, btm_pixel(at), 0).r;
}

fn btm_normal(at: vec2<f32>) -> vec3<f32> {
    let f = textureLoad(btm_face_picture, btm_pixel(at), 0);
    // nothing is known of the black
    if (f.b == 0.0) { return vec3<f32>(0.0, 1.0, 0.0); }
    return btm_unfolded(f.rg);
}

fn btm_kind(at: vec2<f32>) -> i32 {
    return i32(round(textureLoad(btm_face_picture, btm_pixel(at), 0).b * 1023.0));
}

fn btm_unit(at: vec2<f32>) -> i32 {
    let n = vec2<i32>(round(textureLoad(btm_unit_picture, btm_pixel(at), 0).rg * 255.0));
    return n.x * 256 + n.y;
}

fn btm_over(at: vec2<f32>) -> i32 {
    return i32(round(textureLoad(btm_unit_picture, btm_pixel(at), 0).b * 255.0));
}

fn btm_sight(at: vec2<f32>) -> i32 {
    let f = textureLoad(btm_face_picture, btm_pixel(at), 0);
    if (f.b == 0.0) { return 0; }
    return select(2, 1, f.a > 0.5);
}

fn btm_ground(at: vec2<f32>) -> f32 {
    return textureLoad(btm_ground_picture, btm_pixel(at), 0).r;
}

fn btm_map_size() -> vec2<f32> {
    return btm_map.size;
}

// A cell's height is that of its corner, and a texture's value is in the middle of its texel.
fn btm_map_height(point: vec2<f32>) -> f32 {
    let size = vec2<f32>(textureDimensions(btm_cells));
    return textureSampleLevel(btm_cells, btm_sampler, (point / 16.0 + 0.5) / size, 0.0).r * 255.0;
}

fn btm_map_colour(point: vec2<f32>) -> vec3<f32> {
    let p = vec2<i32>(clamp(floor(point), vec2<f32>(0.0), max(btm_map.size - 1.0, vec2<f32>(0.0))));
    let tile = i32(textureLoad(btm_tile_map, p / 32, 0).r);
    let wide = max(i32(textureDimensions(btm_tiles).x) / 32, 1);
    let index = textureLoad(btm_tiles, vec2<i32>(tile % wide, tile / wide) * 32 + p % 32, 0).r;
    return btm_map.colours[min(index, 255u)].rgb;
}

// The place under a pixel of the pass's target: the world's pixel, or that of a picture with a size of its own.
fn btm_place(pixel: vec2<f32>) -> vec2<f32> {
    return (pixel - btm_own.origin) / btm_own.fine;
}

fn btm_setting(n: i32) -> i32 {
    if (n < 1 || n > 64) { return 0; }
    let k = clamp(n - 1, 0, 63);
    return btm_own.settings[k / 4][k % 4];
}
