
@fragment
fn btm_fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let c: vec3<f32> = effect(btm_place(p.xy));
    return vec4<f32>(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
