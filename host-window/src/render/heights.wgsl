
// ---------------------------------------------------------------- the heights
// Goes after shader.wgsl. The second target holds the height of what shows, for the shaders of mods; its alpha 0 leaves it as it is.

struct WithHeight {
    @location(0) colour: vec4<f32>,
    @location(1) height: vec4<f32>,
}

// A height as the lists hold it, which 0 says is none.
fn marked(code: u32) -> vec4<f32> {
    return vec4<f32>(f32(code) - 32768.0, 0.0, 0.0, select(0.0, 1.0, code != 0u));
}

@fragment
fn over_height_fs(q: QuadOut) -> WithHeight {
    return WithHeight(over_pixel(q), marked(q.what.w & 0xffffu));
}

struct MeshHeight {
    @location(0) colour: vec4<f32>,
    @location(1) height: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

@fragment
fn mesh_height_fs(m: MeshOut) -> MeshHeight {
    let p = mesh_pixel(m);
    return MeshHeight(p.colour, marked(mesh_code(items[m.item], p.colour.a)) + vec4<f32>(m.z, 0.0, 0.0, 0.0), p.depth);
}

// The height that a model with this alpha here has over its pieces'. What lets the world through leaves what is there, unless its look is solid.
fn mesh_code(it: Item, alpha: f32) -> u32 {
    return select(0u, it.bits >> 16u, alpha >= 1.0 || (it.more & SOLID) != 0u);
}

struct Ground {
    // Where the map's corner is in the frame.
    corner: vec2<f32>,
    pad: vec2<f32>,
    clip: vec4<f32>,
    // The first cell, and how many there are in a row.
    first: vec2<i32>,
    across: i32,
    pad1: i32,
}

@group(1) @binding(0) var<uniform> ground: Ground;
@group(1) @binding(1) var cells: texture_2d<f32>;

struct GroundOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(linear) height: f32,
}

fn ground_corner(v: u32, n: u32) -> vec2<i32> {
    var order = array<vec2<i32>, 6>(vec2<i32>(0, 0), vec2<i32>(1, 0), vec2<i32>(0, 1), vec2<i32>(0, 1), vec2<i32>(1, 0), vec2<i32>(1, 1));
    return ground.first + vec2<i32>(i32(n) % ground.across, i32(n) / ground.across) + order[v];
}

// Past the map's last cells it goes on as high as they are.
fn cell_height(c: vec2<i32>) -> f32 {
    return round(textureLoad(cells, min(c, vec2<i32>(textureDimensions(cells)) - 1), 0).r * 255.0);
}

fn ground_place(c: vec2<i32>, h: f32) -> vec4<f32> {
    return to_clip(vec2<f32>(c) * 16.0 - vec2<f32>(0.0, h * 0.5) + ground.corner, 0.0);
}

// The map's cells from north to south, so that a hill covers what is behind it.
@vertex
fn ground_vs(@builtin(vertex_index) v: u32, @builtin(instance_index) n: u32) -> GroundOut {
    let c = ground_corner(v, n);
    let h = cell_height(c);
    return GroundOut(ground_place(c, h), h);
}

@fragment
fn ground_fs(o: GroundOut) -> WithHeight {
    if (cut(floor(o.pos.xy / g.scale), ground.clip)) { discard; }
    return WithHeight(vec4<f32>(0.0), vec4<f32>(o.height, 0.0, 0.0, 1.0));
}
