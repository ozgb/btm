// Step 2 of 5, from "near" into "mid", which has a quarter of its pixels each way: the light, spread a little.
fn effect(at: vec2<f32>) -> vec3<f32> {
    // How many places a pixel of "near" is wide and high.
    let pixel = btm_view.size / btm_picture_size(0);
    var light = vec3<f32>(0.0);
    var weights = 0.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let off = vec2<f32>(f32(x), f32(y)) * 1.5;
            let weight = exp(-dot(off, off) / 9.0);
            light += btm_picture(0, at + off * pixel).rgb * weight;
            weights += weight;
        }
    }
    return light / weights;
}
