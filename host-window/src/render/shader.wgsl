struct Globals {
    // The frame's size in its own pixels.
    frame: vec2<f32>,
    // Target pixels a frame pixel.
    scale: f32,
    // One over the number of depth slices of the pass.
    slice: f32,
    pal: array<vec4<f32>, 256>,
    // The colour each entry has under water.
    tint: array<vec4<f32>, 256>,
}

struct Piece {
    r0: vec4<f32>,
    r1: vec4<f32>,
    r2: vec4<f32>,
    // Bit 0 visible, bit 1 kept; the number of faces drawn before the piece's.
    bits: u32,
    first_face: u32,
    pad0: u32,
    pad1: u32,
}

struct Item {
    origin: vec2<f32>,
    z_add: f32,
    slice: f32,
    clip: vec4<f32>,
    pieces: u32,
    light: u32,
    // The upper half is the unit's number, for faces.wgsl.
    colour: u32,
    // The upper half is for heights.wgsl, and the 4 bits below it for faces.wgsl.
    bits: u32,
    water: f32,
    faces: f32,
    alpha: f32,
    level: f32,
    low: f32,
    above: i32,
    below: i32,
    between: i32,
    // A colour that is mixed in, as `tinted` takes it, and those above the part `split` of the height, with their alpha.
    tint: u32,
    above_tint: u32,
    above_alpha: f32,
    split: f32,
    // Gives the part of its height a point has.
    up: vec3<f32>,
    // How much of the light and shade each of the two tints has, a byte each, and `SOLID`.
    more: u32,
    // How far its top goes to the right and down.
    bend: vec2<f32>,
}

// The item has a height where it lets the world through too.
const SOLID: u32 = 0x10000u;
// The item is what doesn't show of a solid one, at an alpha of 0, for its heights alone.
const UNSEEN: u32 = 0x20000u;
// Only what lets nothing through is drawn of the item: another has the rest.
const DENSE: u32 = 0x40000u;

// The colour with some of another in it: its red, green and blue, and how much. `shade` is how much of the light and shade that has.
fn tinted(c: vec3<f32>, code: u32, shade: f32) -> vec3<f32> {
    if (code == 0u) { return c; }
    let by = unpack4x8unorm(code);
    return mix(c, by.rgb * mix(1.0, dot(c, vec3<f32>(0.299, 0.587, 0.114)), shade), by.a);
}

struct TexRef {
    first: u32,
    count: u32,
    // 0 one frame, 1 a frame a team colour, 2 animated.
    kind: u32,
    // Animated: the frame shown. A frame a team colour: the first of the frames for the replaced colours, or 0.
    now: u32,
}

@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var kept_pages: texture_2d_array<u32>;
@group(0) @binding(2) var frame_pages: texture_2d_array<u32>;
@group(0) @binding(3) var tile_map: texture_2d<u32>;
@group(0) @binding(4) var tiles: texture_2d<u32>;
@group(0) @binding(5) var behind: texture_2d<f32>;
@group(0) @binding(6) var<storage, read> pieces: array<Piece>;
@group(0) @binding(7) var<storage, read> items: array<Item>;
@group(0) @binding(8) var<storage, read> rects: array<vec4<u32>>;
@group(0) @binding(9) var<storage, read> texrefs: array<TexRef>;
@group(0) @binding(10) var<storage, read> lights: array<f32>;
@group(0) @binding(11) var view: texture_2d<f32>;
@group(0) @binding(12) var source: texture_2d<f32>;
// Per player's colour that can be replaced: the colours its pixels have for the indexes, and those under water.
@group(0) @binding(13) var<storage, read> players: array<vec4<f32>>;

// A cell is its index, and whose it is: 0 no player's, else one more than the player's colour.
fn colour(cell: vec2<u32>) -> vec3<f32> {
    if (cell.y != 0u) { return players[(cell.y - 1u) * 512u + cell.x].rgb; }
    return g.pal[cell.x].rgb;
}

fn colour_wet(cell: vec2<u32>) -> vec3<f32> {
    if (cell.y != 0u) { return players[(cell.y - 1u) * 512u + 256u + cell.x].rgb; }
    return g.tint[cell.x].rgb;
}

fn colour_in(cell: vec2<u32>, wet: bool) -> vec3<f32> {
    if (wet) { return colour_wet(cell); }
    return colour(cell);
}

fn to_clip(p: vec2<f32>, z: f32) -> vec4<f32> {
    return vec4<f32>(p.x / g.frame.x * 2.0 - 1.0, 1.0 - p.y / g.frame.y * 2.0, z, 1.0);
}

// ---------------------------------------------------------------- quads

const FLAT: u32 = 0u;
const PICTURE: u32 = 1u;
const GLYPH: u32 = 2u;
const TERRAIN: u32 = 3u;
const DARKEN: u32 = 4u;
const LIGHTEN_ROWS: u32 = 5u;
const HOLE: u32 = 6u;
const VIEW: u32 = 7u;
const SURFACE: u32 = 8u;

const FRAME_PAGE: u32 = 0x100u;
const WHOLE: u32 = 0x200u;
const CHECKED: u32 = 0x400u;
const BLACK: u32 = 0x800u;

struct QuadIn {
    @location(0) p01: vec4<f32>,
    @location(1) p23: vec4<f32>,
    @location(2) t01: vec4<f32>,
    @location(3) t23: vec4<f32>,
    @location(4) clip: vec4<f32>,
    @location(5) cells: vec4<f32>,
    @location(6) what: vec4<u32>,
    @location(7) how: vec4<f32>,
}

struct QuadOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) clip: vec4<f32>,
    @location(2) @interpolate(flat) cells: vec4<f32>,
    @location(3) @interpolate(flat) what: vec4<u32>,
    @location(4) @interpolate(flat) how: vec4<f32>,
}

@vertex
fn quad_vs(@builtin(vertex_index) v: u32, q: QuadIn) -> QuadOut {
    var p = array<vec2<f32>, 4>(q.p01.xy, q.p01.zw, q.p23.xy, q.p23.zw);
    var t = array<vec2<f32>, 4>(q.t01.xy, q.t01.zw, q.t23.xy, q.t23.zw);
    var order = array<u32, 6>(0u, 1u, 2u, 0u, 2u, 3u);
    let k = order[v];
    var o: QuadOut;
    o.pos = to_clip(p[k], 0.0);
    o.uv = t[k];
    o.clip = q.clip;
    o.cells = q.cells;
    o.what = q.what;
    o.how = q.how;
    return o;
}

fn cut(f: vec2<f32>, clip: vec4<f32>) -> bool {
    return f.x < clip.x || f.y < clip.y || f.x >= clip.z || f.y >= clip.w;
}

// The picture's cell under the fragment: its index, whose it is and whether it is present.
fn cell(q: QuadOut) -> vec3<u32> {
    let c = vec2<i32>(clamp(floor(q.uv), q.cells.xy, q.cells.zw));
    let page = i32(q.what.y);
    var t: vec4<u32>;
    if ((q.what.x & FRAME_PAGE) != 0u) {
        t = textureLoad(frame_pages, c, page, 0);
    } else {
        t = textureLoad(kept_pages, c, page, 0);
    }
    if ((q.what.x & WHOLE) != 0u) {
        t.g |= 1u;
    }
    return vec3<u32>(t.r, t.g >> 1u, t.g & 1u);
}

fn lit(c: vec3<f32>, by: f32) -> vec3<f32> {
    return min(c * by, vec3<f32>(1.0));
}

// The view under the fragment: the mean of its pixels when it is made smaller, and the nearest one when not.
fn view_at(q: QuadOut) -> vec4<f32> {
    let n = vec2<i32>(clamp(ceil(q.how.xy - 0.001), vec2<f32>(1.0), vec2<f32>(8.0)));
    var sum = vec3<f32>(0.0);
    for (var y = 0; y < n.y; y++) {
        for (var x = 0; x < n.x; x++) {
            let at = q.uv + ((vec2<f32>(f32(x), f32(y)) + 0.5) / vec2<f32>(n) - 0.5) * q.how.xy;
            sum += textureLoad(view, vec2<i32>(clamp(floor(at), q.cells.xy, q.cells.zw)), 0).rgb;
        }
    }
    return vec4<f32>(sum / f32(n.x * n.y), 1.0);
}

// How many tiles are beside one another in `tiles`, a power of two.
const TILES_ACROSS: u32 = 256u;
const TILES_ACROSS_BITS: u32 = 8u;

// The map's tiles, each of 32 by 32 pixels, and nothing left of the map and above it. The quad's cells are the size of the tile map.
// It doesn't discard: Direct3D's older compiler then misses a value that it returns.
fn terrain_at(f: vec2<f32>, q: QuadOut) -> vec4<f32> {
    let m = vec2<i32>(f) + vec2<i32>(q.how.xy);
    let on = vec2<u32>(m);
    let at = on >> vec2<u32>(5u);
    var tile = 0u;
    if (at.x < u32(q.cells.x) && at.y < u32(q.cells.y)) {
        tile = textureLoad(tile_map, at, 0).r;
    }
    let c = (vec2<u32>(tile & (TILES_ACROSS - 1u), tile >> TILES_ACROSS_BITS) << vec2<u32>(5u)) | (on & vec2<u32>(31u));
    let there = select(1.0, 0.0, m.x < 0 || m.y < 0);
    return vec4<f32>(g.pal[textureLoad(tiles, c, 0).r].rgb, there);
}

@fragment
fn terrain_fs(q: QuadOut) -> @location(0) vec4<f32> {
    let f = floor(q.pos.xy / g.scale);
    if (cut(f, q.clip)) { discard; }
    let ground = terrain_at(f, q);
    if (ground.a == 0.0) { discard; }
    return ground;
}

// Source over: the colour comes premultiplied.
@fragment
fn over_fs(q: QuadOut) -> @location(0) vec4<f32> {
    return over_pixel(q);
}

fn over_pixel(q: QuadOut) -> vec4<f32> {
    let f = floor(q.pos.xy / g.scale);
    if (cut(f, q.clip)) { discard; }
    if ((q.what.x & CHECKED) != 0u && ((i32(f.x) + i32(f.y) + i32(q.how.z)) & 1) != 0) { discard; }
    var index = q.what.z;
    var owner = 0u;
    var tint = 0u;
    switch (q.what.x & 0xffu) {
        case PICTURE: {
            let t = cell(q);
            if (t.z == 0u) { discard; }
            index = t.x;
            owner = t.y;
            tint = q.what.z;
        }
        case GLYPH: {
            let t = cell(q);
            index = select((q.what.z >> 8u) & 255u, q.what.z & 255u, t.x != 0u);
            if (index == ((q.what.z >> 16u) & 255u)) { discard; }
        }
        case TERRAIN: {
            let ground = terrain_at(f, q);
            if (ground.a == 0.0) { discard; }
            return ground;
        }
        case DARKEN: {
            return vec4<f32>(0.0, 0.0, 0.0, q.how.y);
        }
        case HOLE: {
            return vec4<f32>(0.0);
        }
        case VIEW: {
            return view_at(q);
        }
        case SURFACE: {
            return vec4<f32>(textureLoad(source, vec2<i32>(clamp(floor(q.uv), q.cells.xy, q.cells.zw)), 0).rgb, 1.0);
        }
        default: {}
    }
    if ((q.what.x & BLACK) != 0u) {
        index = 0u;
        owner = 0u;
    }
    return vec4<f32>(tinted(lit(colour(vec2<u32>(index, owner)), q.how.x), tint, q.how.z) * q.how.y, q.how.y);
}

// The target times (1 + the colour).
@fragment
fn lighten_fs(q: QuadOut) -> @location(0) vec4<f32> {
    return lighten_pixel(q);
}

fn lighten_pixel(q: QuadOut) -> vec4<f32> {
    let f = floor(q.pos.xy / g.scale);
    if (cut(f, q.clip)) { discard; }
    var by = q.how.x;
    if ((q.what.x & 0xffu) == LIGHTEN_ROWS) {
        let t = cell(q);
        let row = i32(t.x) - i32(q.how.z);
        if (t.z == 0u || i32(t.x) == i32(q.how.w) || row < 0 || row > 31) { discard; }
        by = f32(row) / 30.0;
    }
    return vec4<f32>(by, by, by, 1.0);
}

@fragment
fn gray_fs(q: QuadOut) -> @location(0) vec4<f32> {
    return gray_pixel(q);
}

fn gray_pixel(q: QuadOut) -> vec4<f32> {
    let f = floor(q.pos.xy / g.scale);
    if (cut(f, q.clip)) { discard; }
    if ((q.what.x & 0xffu) == PICTURE && cell(q).z == 0u) { discard; }
    let c = textureLoad(behind, vec2<i32>(q.pos.xy), 0).rgb;
    return vec4<f32>(vec3<f32>((c.r + c.g + c.b) / 3.0), 1.0);
}

// ---------------------------------------------------------------- models

const NO_DEPTH: u32 = 1u;
const SHADOW: u32 = 2u;
const SKEWED: u32 = 4u;
const TINTED: u32 = 8u;
const HOVER: u32 = 16u;
const BUILDING: u32 = 32u;
const ALL_LIVE: u32 = 64u;
const ALL_KEPT: u32 = 128u;
const KEPT_ONLY: u32 = 256u;
const WIRE: u32 = 512u;
const SMOOTH: u32 = 1024u;
const REPLACED: u32 = 2048u;

const NONE: u32 = 0xffffffffu;

struct MeshIn {
    @location(0) p: vec3<f32>,
    @location(1) uv: vec2<f32>,
    // The piece, the texture (or 0x80000000 and a colour), the vertex's place in the lights and the face in its piece.
    @location(2) at: vec4<u32>,
    @location(3) normal: vec3<f32>,
}

struct MeshOut {
    @invariant @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(linear) uv: vec2<f32>,
    @location(1) @interpolate(linear) z: f32,
    @location(2) @interpolate(linear) light: f32,
    @location(3) @interpolate(flat) rect: vec4<u32>,
    @location(4) @interpolate(flat) item: u32,
    @location(5) @interpolate(flat) order: f32,
    // 0 a piece drawn as it is, 1 one of the model's kept picture, 2 one that is smoothed.
    @location(6) @interpolate(flat) kept: u32,
    // The part of its height it is at.
    @location(7) @interpolate(linear) high: f32,
    // The item's: a pixel that needs no more of it than this reads none of it.
    @location(8) @interpolate(flat) clip: vec4<f32>,
    // Its water, its slice and its alpha.
    @location(9) @interpolate(flat) own: vec3<f32>,
    @location(10) @interpolate(flat) bits: u32,
}

struct MeshPixel {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

@vertex
fn mesh_vs(v: MeshIn, @builtin(instance_index) n: u32) -> MeshOut {
    let it = items[n];
    let piece = pieces[it.pieces + v.at.x];
    var o: MeshOut;
    o.item = n;
    o.clip = it.clip;
    o.own = vec3<f32>(it.water, it.slice, it.alpha);
    o.bits = it.bits;
    o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    let kept = (it.bits & ALL_LIVE) == 0u && ((it.bits & ALL_KEPT) != 0u || (piece.bits & 2u) != 0u);
    if ((piece.bits & 1u) == 0u || ((it.bits & KEPT_ONLY) != 0u && !kept)) { return o; }

    // The outline is of the faces turned to the viewer.
    if ((it.bits & WIRE) != 0u && dot(piece.r1.xyz, v.normal) - dot(piece.r2.xyz, v.normal) * 0.5 <= 0.0) { return o; }

    // An invalid second word is a flat colour in the first.
    o.rect = vec4<u32>(v.at.y & 255u, NONE, 0u, 0u);
    if ((v.at.y & 0x80000000u) == 0u) {
        let t = texrefs[v.at.y];
        var frame = 0u;
        if (t.kind == 1u) { frame = it.colour & 0xffffu; }
        if (t.kind == 2u && !kept) { frame = t.now; }
        if (frame >= t.count) { return o; }
        o.rect = rects[t.first + frame];
        if (t.kind == 1u && t.now != 0u && (it.bits & REPLACED) != 0u) {
            let own = rects[t.now + frame];
            if (own.w != 0u) { o.rect = own; }
        }
        if (o.rect.w == 0u) { return o; }
    }

    let h = vec4<f32>(v.p, 1.0);
    var p = vec3<f32>(dot(piece.r0, h), dot(piece.r1, h), dot(piece.r2, h));
    o.high = dot(it.up, p);
    if (any(it.bend != vec2<f32>(0.0))) {
        // looks.rs's `bent`
        let high = max(o.high, 0.0);
        let by = it.bend * high * (0.7 + 0.3 * high);
        p += vec3<f32>(by.x, 0.0, -by.y);
    }
    var s = vec2<f32>(p.x, -p.z - p.y * 0.5);
    if ((it.bits & SKEWED) != 0u) { s = vec2<f32>(p.x + p.y * 0.25, -p.z - p.y * 0.25); }
    o.z = p.y + it.z_add;
    o.uv = v.uv;
    // The game builds these at twice the size and shrinks them; at a larger scale there is nothing to make up for.
    o.kept = select(0u, select(1u, 2u, (it.bits & SMOOTH) != 0u && g.scale < 2.0), kept);
    o.light = 1.0;
    if (it.light != NONE && kept) { o.light = lights[it.light + v.at.z] * 0.06875; }

    o.order = f32(piece.first_face + v.at.w + 1u) / (it.faces + 2.0);
    var d = (clamp(o.z, 0.0, 255.0) + o.order) / 258.0;
    if ((it.bits & NO_DEPTH) != 0u) { d = o.order; }
    if ((it.bits & SHADOW) != 0u) { d = 0.5; }
    if ((it.bits & WIRE) != 0u) { d += 1.0 / 258.0; }
    o.pos = to_clip(it.origin + s, (it.slice + d) * g.slice);
    return o;
}

// The index under the fragment and whose it is.
fn mesh_cell(m: MeshOut, uv: vec2<f32>) -> vec2<u32> {
    if (m.rect.y == NONE) { return vec2<u32>(m.rect.x, 0u); }
    let size = vec2<f32>(m.rect.zw);
    let c = clamp(floor(uv * size), vec2<f32>(0.0), size - 1.0);
    let at = vec2<u32>(m.rect.x & 0xffffu, m.rect.x >> 16u) + vec2<u32>(c);
    let t = textureLoad(kept_pages, vec2<i32>(at), i32(m.rect.y), 0);
    return vec2<u32>(t.r, t.g >> 1u);
}

@fragment
fn mesh_fs(m: MeshOut) -> MeshPixel {
    return mesh_pixel(m);
}

// A hovering model is cut at its foot, which a leaned one has where its foot has gone.
fn cut_off(m: MeshOut, it: Item) -> bool {
    return (it.bits & HOVER) != 0u && select(m.z <= 125.0, m.high <= 0.0, any(it.up != vec3<f32>(0.0)));
}

// The model's own colour under the fragment, where it has one. `dx` and `dy`: a quarter of the way to the next pixel.
fn mesh_colour(m: MeshOut, dx: vec2<f32>, dy: vec2<f32>) -> vec3<f32> {
    if (cut(floor(m.pos.xy / g.scale), m.clip)) { discard; }
    // Under water it has other colours.
    let under = m.z <= m.own.x;
    if (under && (m.bits & TINTED) == 0u) { discard; }
    var plain = vec3<f32>(0.0);
    // Index 1 is the key of the pictures the game draws its models on.
    var hole = false;
    if (m.kept == 2u && m.rect.y != NONE) {
        var at = array<vec2<f32>, 4>(m.uv - dx - dy, m.uv + dx - dy, m.uv - dx + dy, m.uv + dx + dy);
        var n = 0.0;
        for (var i = 0; i < 4; i++) {
            let one = mesh_cell(m, at[i]);
            if (one.x != 1u) {
                plain += colour_in(one, under);
                n += 1.0;
            }
        }
        hole = n == 0.0;
        plain /= max(n, 1.0);
    } else {
        let own = mesh_cell(m, m.uv);
        hole = own.x == 1u;
        plain = colour_in(own, under);
    }
    if (hole && (m.kept != 0u || (m.bits & NO_DEPTH) == 0u)) { discard; }
    return plain;
}

// The game compares whole heights, and of two faces at one height the later one shows: faces lie a fraction above others.
fn mesh_depth(m: MeshOut) -> f32 {
    var d = (floor(clamp(m.z, 0.0, 255.0)) + m.order) / 258.0;
    if ((m.bits & NO_DEPTH) != 0u) { d = m.order; }
    return (m.own.y + d) * g.slice;
}

// `mesh_fs` of an item that lets nothing through and has none of what is asked for there.
@fragment
fn mesh_plain_fs(m: MeshOut) -> MeshPixel {
    let c = mesh_colour(m, dpdx(m.uv) * 0.25, dpdy(m.uv) * 0.25);
    return MeshPixel(vec4<f32>(lit(c, m.light), 1.0), mesh_depth(m));
}

fn mesh_pixel(m: MeshOut) -> MeshPixel {
    let it = items[m.item];
    var plain = mesh_colour(m, dpdx(m.uv) * 0.25, dpdy(m.uv) * 0.25);
    var light = m.light;
    if ((it.bits & BUILDING) != 0u) {
        var act = it.between;
        if (m.z < it.low) { act = it.below; } else if (m.z >= it.level) { act = it.above; }
        if (act == -2) { discard; }
        if (act >= 0) {
            plain = colour_in(vec2<u32>(u32(act), 0u), m.z <= it.water);
            light = 1.0;
        }
    }
    var c = lit(plain, light);
    if (cut_off(m, it)) { discard; }
    var alpha = it.alpha;
    if (m.high >= it.split) {
        alpha = it.above_alpha;
        c = tinted(c, it.above_tint, unpack4x8unorm(it.more).y);
    } else {
        c = tinted(c, it.tint, unpack4x8unorm(it.more).x);
    }
    if ((alpha == 0.0) != ((it.more & UNSEEN) != 0u)) { discard; }
    if (alpha < 1.0 && (it.more & DENSE) != 0u) { discard; }
    return MeshPixel(vec4<f32>(c * alpha, alpha), mesh_depth(m));
}

@fragment
fn shadow_fs(m: MeshOut) -> @location(0) vec4<f32> {
    return shadow_pixel(m);
}

fn shadow_pixel(m: MeshOut) -> vec4<f32> {
    if (cut(floor(m.pos.xy / g.scale), m.clip)) { discard; }
    if (m.z <= m.own.x) { discard; }
    if ((m.bits & HOVER) != 0u) {
        if (cut_off(m, items[m.item])) { discard; }
    }
    return vec4<f32>(0.0, 0.0, 0.0, 0.5 * m.own.z);
}

@fragment
fn wire_fs(m: MeshOut) -> @location(0) vec4<f32> {
    return wire_pixel(m);
}

fn wire_pixel(m: MeshOut) -> vec4<f32> {
    let it = items[m.item];
    if (cut(floor(m.pos.xy / g.scale), it.clip)) { discard; }
    if (cut_off(m, it)) { discard; }
    if (m.z <= it.water) {
        if ((it.bits & TINTED) == 0u) { discard; }
        return vec4<f32>(g.tint[it.between].rgb * it.alpha, it.alpha);
    }
    return vec4<f32>(g.pal[it.between].rgb * it.alpha, it.alpha);
}
