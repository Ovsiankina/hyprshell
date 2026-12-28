// Paint swirl: polar twist around an eye, five rounds of sine feedback,
// distance bands in four hard inks. Same method as the Balatro background,
// written from scratch for hyprshell. One full-screen triangle, no vertex
// buffer, premultiplied output.
//
// Per panel:  fs_main, one pass at full resolution. Eye inside the panel.
// Per screen: fs_field into a half-size R16Float target, then fs_ink to the
//             surface. Eye at the centre of the output for every surface.
// Still:      draw fs_main once and stop.
//
// The window onto the paint is cut in the shader: elliptical corners and an
// inset on each side, which is what the opening animations move. How it ends
// is a mask of up to seven pieces, which never moves (specs/swirl.md, Cuts).

struct Uniforms {
    // Widget rectangle in physical pixels of the current render target.
    rect: vec4<f32>,
    // Widget origin and eye, logical px. Both relative to the panel when the
    // swirl is per panel, both relative to the output when it is per screen.
    place: vec4<f32>,
    // seconds * speed + seed, logical px per field unit (output diagonal / 30),
    // output diagonal in logical px, physical px per logical px of the target.
    time: vec4<f32>,
    // contrast, band width, twist, turn.
    shape: vec4<f32>,
    // Corner radii in logical px: top left, top right, bottom right, bottom left.
    radii_x: vec4<f32>,
    radii_y: vec4<f32>,
    // How much is cut from the top, right, bottom and left, in logical px.
    inset: vec4<f32>,
    // The four swirl inks, most to least. Opaque. Multiplied by 0.8 at night.
    inks: array<vec4<f32>, 4>,
    // The cut's strip, logical px: its length towards the cut end, across,
    // 1 if it runs down the window, 1 if it ends at the left or the top.
    // A length of 0: the window is whole.
    cut: vec4<f32>,
    // The dot of `gap` in the strip: x, y, radius.
    spot: vec4<f32>,
    // The pieces that are left, two entries each. A piece lies between two
    // sides; a side is where it is at the top, at the bend, at the bottom.
    // First entry: one side, and how far down the bend is. Second: the other.
    pieces: array<vec4<f32>, 14>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
// Only used by fs_ink.
@group(1) @binding(0) var field_texture: texture_2d<f32>;
@group(1) @binding(1) var field_sampler: sampler;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> VertexOut {
    var out: VertexOut;
    let x = f32(i32(i & 1u) * 4 - 1);
    let y = f32(i32(i >> 1u) * 4 - 1);
    out.position = vec4<f32>(x, y, 0.0, 1.0);
    return out;
}

// What the cut leaves of a point of the window, logical px from its corner.
fn mask(p: vec2<f32>) -> f32 {
    if (u.cut.x <= 0.0) {
        return 1.0;
    }
    var q = select(p, p.yx, u.cut.z > 0.5);
    if (u.cut.w > 0.5) {
        q.x = u.cut.x - q.x;
    }
    var left = 0.0;
    for (var i = 0; i < 7; i++) {
        let near = u.pieces[2 * i];
        let far = u.pieces[2 * i + 1];
        // The half of the sides this point lies beside, and how far down it.
        let upper = q.y < near.w;
        let span = max(select(u.cut.y - near.w, near.w, upper), 0.001);
        let t = select(q.y - near.w, q.y, upper) / span;
        let a = select(near.yz, near.xy, upper);
        let b = select(far.yz, far.xy, upper);
        // Across to each side, turned into the distance to its line.
        let da = (q.x - mix(a.x, a.y, t)) * span / length(vec2<f32>(a.y - a.x, span));
        let db = (mix(b.x, b.y, t) - q.x) * span / length(vec2<f32>(b.y - b.x, span));
        left = max(left, clamp(min(da, db) * u.time.w + 0.5, 0.0, 1.0));
    }
    let spot = clamp((u.spot.z - distance(q, u.spot.xy)) * u.time.w + 0.5, 0.0, 1.0);
    return max(left, spot);
}

// Coverage of the window at a physical pixel.
fn window(position: vec2<f32>) -> f32 {
    let size = u.rect.zw / u.time.w;
    let p = (position - u.rect.xy) / u.time.w;
    let left = p.x < size.x * 0.5;
    let top = p.y < size.y * 0.5;
    let i = select(select(2, 3, left), select(1, 0, left), top);
    let r = vec2<f32>(u.radii_x[i], u.radii_y[i]);
    // Distance to the two nearest edges.
    let q = vec2<f32>(select(size.x - p.x, p.x, left), select(size.y - p.y, p.y, top));
    var d = min(q.x, q.y);
    if (r.x > 0.0 && r.y > 0.0 && q.x < r.x && q.y < r.y) {
        let e = (r - q) / r;
        let l = max(length(e), 0.0001);
        d = min(d, (1.0 - l) * l / length(e / r));
    }
    let cut = min(min(p.y - u.inset.x, size.x - u.inset.y - p.x), min(size.y - u.inset.z - p.y, p.x - u.inset.w));
    return clamp(d * u.time.w + 0.5, 0.0, 1.0) * clamp(cut * u.time.w + 0.5, 0.0, 1.0) * mask(p);
}

fn field(position: vec2<f32>) -> f32 {
    let d = u.place.xy + (position - u.rect.xy) / u.time.w - u.place.zw;
    let r = length(d);
    let a = atan2(d.y, d.x) + u.shape.w - u.shape.z * r / u.time.z;
    var p = r / u.time.y * vec2<f32>(cos(a), sin(a));
    let home = p;
    let t = u.time.x * 2.0;
    var q = vec2<f32>(p.x + p.y);
    for (var i = 0; i < 5; i++) {
        q += sin(max(p.x, p.y)) + p;
        p += 0.5 * vec2<f32>(cos(5.1 + 0.353 * q.y + 0.131 * t), sin(q.x - 0.113 * t));
        p -= cos(p.x + p.y) - sin(0.711 * p.x - p.y);
    }
    // Distance from where the point started, so the bands stay even from the
    // eye to the edges.
    return length(p - home * 0.82) * 0.05 * u.shape.x;
}

fn ink(v: f32, slope: f32) -> vec4<f32> {
    let w = clamp(slope * 0.75, 0.0001, 0.4);
    let b = u.shape.y;
    var c = u.inks[0];
    c = mix(c, u.inks[1], smoothstep(b - w, b + w, v));
    c = mix(c, u.inks[2], smoothstep(b * 2.0 - w, b * 2.0 + w, v));
    c = mix(c, u.inks[3], smoothstep(b * 2.9 - w, b * 2.9 + w, v));
    return c;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let v = field(in.position.xy);
    return ink(v, fwidth(v)) * window(in.position.xy);
}

@fragment
fn fs_field(in: VertexOut) -> @location(0) f32 {
    return field(in.position.xy);
}

@fragment
fn fs_ink(in: VertexOut) -> @location(0) vec4<f32> {
    // One texel of the field is two physical pixels on both axes, however
    // the size of the half target was rounded.
    let uv = (in.position.xy - u.rect.xy) * 0.5 / vec2<f32>(textureDimensions(field_texture));
    let v = textureSample(field_texture, field_sampler, uv).r;
    return ink(v, fwidth(v)) * window(in.position.xy);
}
