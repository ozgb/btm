
// What a picture can hold. A number that is none is 0, as it would stay in a picture that is kept and spread in one that is blurred.
fn btm_held(v: vec4<f32>) -> vec4<f32> {
    let number = (bitcast<vec4<u32>>(v) & vec4<u32>(0x7fffffffu)) <= vec4<u32>(0x7f800000u);
    return select(vec4<f32>(0.0), clamp(v, vec4<f32>(-65504.0), vec4<f32>(65504.0)), number);
}
