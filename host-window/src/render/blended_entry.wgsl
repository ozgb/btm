
@fragment
fn btm_fs(v: BtmBetween) -> @location(0) vec4<f32> {
    let c: vec4<f32> = paint(btm_point(v));
    return btm_thinned(c);
}
