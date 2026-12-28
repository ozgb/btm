// The next level of a picture: each pixel is the mean of all that it covers of the level before, by how much of each pixel that is. A side
// that is odd there gives half of it rounded down, and a pixel here then covers parts of three.
@group(0) @binding(0) var from_level: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(select(-1.0, 3.0, i == 1u), select(-1.0, 3.0, i == 2u), 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let sides = vec2<i32>(textureDimensions(from_level));
    let halves = max(sides / 2, vec2<i32>(1));
    let here = vec2<i32>(p.xy);
    // in parts of a pixel there, of which it is `halves` wide and high
    let start = here * sides;
    let first = start / halves;
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < 9; i++) {
        let q = first + vec2<i32>(i % 3, i / 3);
        let covers = min((q + 1) * halves, start + sides) - max(q * halves, start);
        if (covers.x > 0 && covers.y > 0) {
            sum += textureLoad(from_level, q, 0) * (f32(covers.x) / f32(sides.x)) * (f32(covers.y) / f32(sides.y));
        }
    }
    return sum;
}
