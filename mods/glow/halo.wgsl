// Step 4 of 5, into "halo": a small halo, a middle one and a large one in one picture.

// One of the pictures, with the steps between its pixels smoothed: the reads lie half a pixel from each other.
fn soft(k: i32, at: vec2<f32>) -> vec3<f32> {
    let half_pixel = btm_view.size / btm_picture_size(k) * 0.5;
    var light = vec3<f32>(0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            // 4 in the middle, 2 beside it and 1 at the corners, which are 16 together
            let weight = f32((2 - abs(x)) * (2 - abs(y))) / 16.0;
            light += btm_picture(k, at + vec2<f32>(f32(x), f32(y)) * half_pixel).rgb * weight;
        }
    }
    return light;
}

fn effect(at: vec2<f32>) -> vec3<f32> {
    // In the order of "reads" in mod.json: near, mid and far.
    return soft(0, at) * 0.35 + soft(1, at) * 0.6 + soft(2, at) * 0.8;
}
