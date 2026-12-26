struct BtmBetween {
    @builtin(position) place: vec4<f32>,
    @location(0) @interpolate(flat) shape: i32,
    @location(1) a: vec4<f32>,
    @location(2) b: vec4<f32>,
    @location(3) c: vec4<f32>,
}

// A corner that is no number, an infinity or over 1000000 is put behind the near plane, on which all others lie: of its triangle only
// the edge between the other two is left, which covers nothing. The bits say it, as a compiler may take every float for a number.
@vertex
fn btm_vs(@builtin(vertex_index) i: u32, @builtin(instance_index) n: u32) -> BtmBetween {
    let c: BtmCorner = corner(i32(n), i32(i));
    let nowhere = any((bitcast<vec2<u32>>(c.at) & vec2<u32>(0x7fffffffu)) > vec2<u32>(0x49742400u));
    let p = c.at / btm_own.extent * 2.0 - 1.0;
    return BtmBetween(select(vec4<f32>(p.x, -p.y, 0.0, 1.0), vec4<f32>(0.0, 0.0, -1.0, 1.0), nowhere), i32(n), c.a, c.b, c.c);
}

// The colour times its alpha, and that.
fn btm_thinned(c: vec4<f32>) -> vec4<f32> {
    let in_range = clamp(c, vec4<f32>(0.0), vec4<f32>(1.0));
    return vec4<f32>(in_range.rgb * in_range.a, in_range.a);
}

fn btm_point(v: BtmBetween) -> BtmPoint {
    return BtmPoint(btm_place(v.place.xy), v.shape, v.a, v.b, v.c);
}
