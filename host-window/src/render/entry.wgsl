
@vertex
fn btm_vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32((i << 1u) & 2u) * 2.0 - 1.0, 1.0 - f32(i & 2u) * 2.0, 0.0, 1.0);
}

@fragment
fn btm_fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let c: vec3<f32> = effect((p.xy - btm_own.origin) / btm_view.scale);
    return vec4<f32>(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
