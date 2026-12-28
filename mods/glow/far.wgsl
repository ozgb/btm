// Step 3 of 5, from "mid" into "far", again with a quarter of the pixels each way: the light, spread far.
// The picture is so small that a few reads reach over a large part of the view.
fn effect(at: vec2<f32>) -> vec3<f32> {
    // How many places a pixel of "mid" is wide and high.
    let pixel = btm_view.size / btm_picture_size(0);
    var light = vec3<f32>(0.0);
    var weights = 0.0;
    for (var y = -3; y <= 3; y++) {
        for (var x = -3; x <= 3; x++) {
            let off = vec2<f32>(f32(x), f32(y)) * 1.5;
            let weight = exp(-dot(off, off) / 12.0);
            light += btm_picture(0, at + off * pixel).rgb * weight;
            weights += weight;
        }
    }
    return light / weights;
}
