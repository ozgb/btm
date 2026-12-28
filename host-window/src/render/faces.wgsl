// ---------------------------------------------------------------- what shows, and which way it faces
// Goes after heights.wgsl and normals.wgsl. The third target holds the direction (red and green), what it is (blue) and whether the
// fog is gray there (alpha). The fourth holds the number of the unit that shows, in two bytes (red and green), and what lies over what
// shows without a height (blue). A mod's shader reads them as inputs.wgsl says.
// A frame may lack any of the last three.

struct WithFaces {
    @location(0) colour: vec4<f32>,
    @location(1) height: vec4<f32>,
    // Where these are blended, their alpha 0 leaves what is there.
    @location(2) face: vec4<f32>,
    @location(3) unit: vec4<f32>,
}

const GROUND: u32 = 1u;
// In the place of what a quad shows: the gray of the fog, which hides nothing of it.
const GRAY: u32 = 15u;

// A flat picture faces the viewer: up and down the map, as the map's (0, 2, 1) are all at one place of the screen.
const TO_VIEWER = vec3<f32>(0.0, 0.8944272, 0.4472136);

fn face(kept: vec2<f32>, what: u32, shown: bool) -> vec4<f32> {
    return vec4<f32>(kept, f32(what) / 1023.0, select(0.0, 1.0, shown));
}

// 0 for what is no unit.
fn unit(number: u32, shown: bool) -> vec4<f32> {
    return vec4<f32>(f32((number >> 8u) & 255u) / 255.0, f32(number & 255u) / 255.0, 0.0, select(0.0, 1.0, shown));
}

// What lies over what shows, which leaves the number. A thing that hides what is behind it has nothing over it until something is drawn there.
fn over(code: u32) -> vec4<f32> {
    return vec4<f32>(0.0, 0.0, f32(code) / 255.0, select(0.0, 1.0, code != 0u));
}

// Of a quad: what lies over is in the place of what it shows, without a height.
fn quad_over(q: QuadOut) -> vec4<f32> {
    let what = (q.what.w >> 16u) & 15u;
    return over(select(0u, what, (q.what.w & 0xffffu) == 0u && what != GRAY));
}

// Of a model, in the same way.
fn mesh_over(bits: u32) -> vec4<f32> {
    return over(select(0u, (bits >> 12u) & 15u, (bits >> 16u) == 0u));
}

// A quad's last number has its height in the lower half, then 4 bits of what it shows, and 6 and 6 of which way it faces, 0 for a picture.
@fragment
fn over_faces_fs(q: QuadOut) -> WithFaces {
    let what = (q.what.w >> 16u) & 15u;
    let own = q.what.w >> 20u;
    let kept = select(btm_folded(TO_VIEWER), vec2<f32>(f32(own & 63u), f32(own >> 6u)) * (511.0 / 31.0 / 1023.0), own != 0u);
    let height = q.what.w & 0xffffu;
    let shown = height != 0u && what != GRAY;
    return WithFaces(over_pixel(q), marked(height), face(kept, what, shown), unit(u32(q.how.w), shown));
}

// The next ones change of the third target the alpha alone, which keeps the largest it is given, and of the fourth the blue.
@fragment
fn over_mark_fs(q: QuadOut) -> WithFaces {
    return WithFaces(over_pixel(q), vec4<f32>(0.0), vec4<f32>(0.0, 0.0, 0.0, select(0.0, 1.0, (q.what.w >> 16u) == GRAY)), quad_over(q));
}

@fragment
fn lighten_mark_fs(q: QuadOut) -> WithFaces {
    return WithFaces(lighten_pixel(q), vec4<f32>(0.0), vec4<f32>(0.0), quad_over(q));
}

@fragment
fn gray_mark_fs(q: QuadOut) -> WithFaces {
    return WithFaces(gray_pixel(q), vec4<f32>(0.0), vec4<f32>(0.0, 0.0, 0.0, select(0.0, 1.0, (q.what.w >> 16u) == GRAY)), vec4<f32>(0.0));
}

struct MeshFaces {
    @location(0) colour: vec4<f32>,
    @location(1) height: vec4<f32>,
    @location(2) face: vec4<f32>,
    @location(3) unit: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

@fragment
fn mesh_faces_fs(m: MeshOut) -> MeshFaces {
    // A face is flat, so its height grows evenly along the screen, and that says how the face stands.
    let up = vec2<f32>(dpdx(m.z), dpdy(m.z)) * g.scale;
    let n = normalize(vec3<f32>(-up.x, 1.0 + up.y * 0.5, -up.y));
    let p = mesh_pixel(m);
    let it = items[m.item];
    let height = mesh_code(it, p.colour.a);
    let shown = height != 0u;
    return MeshFaces(p.colour, marked(height) + vec4<f32>(m.z, 0.0, 0.0, 0.0), face(btm_folded(n), (it.bits >> 12u) & 15u, shown), unit(it.colour >> 16u, shown), p.depth);
}

@fragment
fn mesh_mark_fs(m: MeshOut) -> MeshFaces {
    let p = mesh_pixel(m);
    // a part of it that hides the world is another item's
    if (p.colour.a >= 1.0) { discard; }
    return MeshFaces(p.colour, vec4<f32>(0.0), vec4<f32>(0.0), mesh_over(items[m.item].bits), p.depth);
}

@fragment
fn shadow_mark_fs(m: MeshOut) -> WithFaces {
    return WithFaces(shadow_pixel(m), vec4<f32>(0.0), vec4<f32>(0.0), mesh_over(items[m.item].bits));
}

// The outline of a unit under construction, of which the parts that are there have a height.
const GHOST: u32 = 7u;

@fragment
fn wire_mark_fs(m: MeshOut) -> WithFaces {
    return WithFaces(wire_pixel(m), vec4<f32>(0.0), vec4<f32>(0.0), over(select(0u, GHOST, ((items[m.item].bits >> 12u) & 15u) != 0u)));
}

struct GroundFace {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(linear) height: f32,
    // How much it rises for a pixel to the right, and for one down the map.
    @location(1) @interpolate(linear) slope: vec2<f32>,
}

// The rise between the two cells beside this one, over their distance. The corners past the last cells are as high as those.
fn rise(c: vec2<i32>, along: vec2<i32>) -> f32 {
    let last = vec2<i32>(textureDimensions(cells)) - 1;
    let a = clamp(c - along, vec2<i32>(0), last);
    let b = min(c + along, last);
    let far = max((b.x - a.x) + (b.y - a.y), 1);
    return (cell_height(b) - cell_height(a)) / (f32(far) * 16.0);
}

@vertex
fn ground_faces_vs(@builtin(vertex_index) v: u32, @builtin(instance_index) n: u32) -> GroundFace {
    let c = ground_corner(v, n);
    let h = cell_height(c);
    return GroundFace(ground_place(c, h), h, vec2<f32>(rise(c, vec2<i32>(1, 0)), rise(c, vec2<i32>(0, 1))));
}

@fragment
fn ground_faces_fs(o: GroundFace) -> WithFaces {
    if (cut(floor(o.pos.xy / g.scale), ground.clip)) { discard; }
    let n = normalize(vec3<f32>(-o.slope.x, 1.0, -o.slope.y));
    return WithFaces(vec4<f32>(0.0), vec4<f32>(o.height, 0.0, 0.0, 1.0), face(btm_folded(n), GROUND, true), unit(0u, true));
}

// The ground alone, on a target of its own.
@fragment
fn ground_alone_fs(o: GroundOut) -> @location(0) vec4<f32> {
    if (cut(floor(o.pos.xy / g.scale), ground.clip)) { discard; }
    return vec4<f32>(o.height, 0.0, 0.0, 1.0);
}
