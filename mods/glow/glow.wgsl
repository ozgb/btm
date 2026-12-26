// Step 5 of 5, onto the world: the light over it.

// The setting, by its place in mod.json.
const STRENGTH: i32 = 1;

fn effect(at: vec2<f32>) -> vec3<f32> {
    let day = btm_world(at);
    let sight = btm_sight(at);
    // What is black is unexplored, or past the map's edge, and gets no light.
    if (sight == 0) { return day; }
    var light = btm_picture(0, at).rgb * f32(btm_setting(STRENGTH)) / 50.0;
    // Less under the gray of the fog.
    if (sight == 1) { light *= 0.5; }
    // The brighter it already is, the less is added, so that nothing goes over white.
    return 1.0 - (1.0 - day) * exp(-light);
}
