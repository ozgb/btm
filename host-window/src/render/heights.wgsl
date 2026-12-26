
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
    return WithHeight(over_pixel(q), marked(q.what.w));
}

struct MeshHeight {
    @location(0) colour: vec4<f32>,
    @location(1) height: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

@fragment
fn mesh_height_fs(m: MeshOut) -> MeshHeight {
    let p = mesh_pixel(m);
    // what lets the world through leaves its height, unless its look is solid
    let it = items[m.item];
    let code = select(0u, it.bits >> 16u, p.colour.a >= 1.0 || (it.more & SOLID) != 0u);
    return MeshHeight(p.colour, marked(code) + vec4<f32>(m.z, 0.0, 0.0, 0.0), p.depth);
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
@group(1) @binding(1) var cells: texture_2d<u32>;

struct GroundOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(linear) height: f32,
}

// The map's cells from north to south, so that a hill covers what is behind it.
@vertex
fn ground_vs(@builtin(vertex_index) v: u32, @builtin(instance_index) n: u32) -> GroundOut {
    var order = array<vec2<i32>, 6>(vec2<i32>(0, 0), vec2<i32>(1, 0), vec2<i32>(0, 1), vec2<i32>(0, 1), vec2<i32>(1, 0), vec2<i32>(1, 1));
    let c = ground.first + vec2<i32>(i32(n) % ground.across, i32(n) / ground.across) + order[v];
    let h = f32(textureLoad(cells, min(c, vec2<i32>(textureDimensions(cells)) - 1), 0).r);
    let p = vec2<f32>(c) * 16.0 - vec2<f32>(0.0, h * 0.5) + ground.corner;
    return GroundOut(to_clip(p, 0.0), h);
}

@fragment
fn ground_fs(o: GroundOut) -> WithHeight {
    if (cut(floor(o.pos.xy / g.scale), ground.clip)) { discard; }
    return WithHeight(vec4<f32>(0.0), vec4<f32>(o.height, 0.0, 0.0, 1.0));
}
