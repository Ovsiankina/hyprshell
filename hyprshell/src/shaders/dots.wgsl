// The lock's ground arriving: a grid of dots that grow until they are one
// flat sheet, in a sweep from the bottom left corner to the top right one.
// The fragment shader is docs/design/lock/HOWTO.md, section 1.

struct Dots {
    // Premultiplied.
    ground: vec4<f32>,
    // The widget's corner and size in physical pixels of the render target.
    rect: vec4<f32>,
    // Milliseconds of the design's 640 since the lock started. On the way out:
    // how much the left and the right edge closed in, how far it was lifted.
    time: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: Dots;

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

// In pitches.
fn dot_radius(a: f32) -> f32 {
    if (a <= 0.0) { return 0.0; }
    if (a < 0.30) { let q = 1.0 - a / 0.30; return 0.41 * (1.0 - q * q); }
    if (a < 0.62) { return 0.41; }
    return 0.41 + 0.32 * pow((min(a, 1.0) - 0.62) / 0.38, 1.6);
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let size = u.rect.zw;
    let pos = in.position.xy - u.rect.xy + vec2<f32>(0.0, u.time.w);
    if (pos.x < u.time.y || pos.x > size.x - u.time.z || pos.y > size.y) { return vec4<f32>(0.0); }
    let pitch = size.y / 72.0;
    // Origin bottom left, 1 unit = 1 cell.
    let p = vec2<f32>(pos.x, size.y - pos.y) / pitch;
    let last = ceil(size.x / pitch) + 72.0 - 2.0;
    var cover = 0.0;
    // A dot grows past its own cell, so look at the neighbours too.
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let cell = floor(p) + vec2<f32>(f32(x), f32(y));
            let a = (u.time.x - 400.0 * (cell.x + cell.y) / last) / 240.0;
            let r = dot_radius(a);
            let d = distance(p, cell + 0.5);
            if (r > 0.0) { cover = max(cover, clamp((r - d) * pitch + 0.5, 0.0, 1.0)); }
        }
    }
    return u.ground * cover;
}
