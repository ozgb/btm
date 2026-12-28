
struct BtmThing {
    @location(0) colour: vec4<f32>,
    // Their alpha 0 leaves the height that is there, which way it faces, and which unit it is.
    @location(1) height: vec4<f32>,
    @location(2) face: vec4<f32>,
    // No unit, and nothing that lies over it.
    @location(3) unit: vec4<f32>,
}

fn btm_is_number(v: f32) -> bool {
    return (bitcast<u32>(v) & 0x7fffffffu) < 0x7f800000u;
}

@fragment
fn btm_fs(v: BtmBetween) -> BtmThing {
    let s: BtmSolid = paint(btm_point(v));
    let c = btm_thinned(s.colour);
    let height = select(0.0, clamp(s.height, -32767.0, 32767.0), btm_is_number(s.height));
    // a direction without a length is straight up
    let long = dot(s.normal, s.normal);
    let normal = select(vec3<f32>(0.0, 1.0, 0.0), s.normal, btm_is_number(long) && long > 1e-12);
    let shown = step(0.5, c.a);
    return BtmThing(c, vec4<f32>(height, 0.0, 0.0, shown), vec4<f32>(btm_folded(normal), f32(BTM_MOD) / 1023.0, shown), vec4<f32>(0.0, 0.0, 0.0, shown));
}
