// The mark of the focus: a polygon with a thin line inside its edge, taken
// apart by a Bayer dither from its tips to its middle. One quad, premultiplied
// output, no texture. Same conventions as living.wgsl.

struct Uniforms {
    // The surface in physical pixels of the render target.
    rect: vec4<f32>,
    // Both premultiplied.
    fill: vec4<f32>,
    line: vec4<f32>,
    // Number of corners, width of the line and size of a dither cell in
    // physical px, how much is gone: 0 is whole, 1 is nothing.
    info: vec4<f32>,
    // x, y around the middle, 1 = half the surface.
    corners: array<vec4<f32>, 16>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
};

// One triangle over the viewport, which is set to `rect`.
@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> VertexOut {
    var out: VertexOut;
    let x = f32(i32(i & 1u) * 4 - 1);
    let y = f32(i32(i >> 1u) * 4 - 1);
    out.position = vec4<f32>(x, y, 0.0, 1.0);
    return out;
}

// Distance to the edge of the polygon in physical px, negative inside.
fn edge(p: vec2<f32>, half: f32) -> f32 {
    let n = i32(u.info.x);
    var d = 1e9;
    var side = 1.0;
    var b = u.corners[n - 1].xy * half;
    for (var i = 0; i < n; i++) {
        let a = u.corners[i].xy * half;
        let e = b - a;
        let w = p - a;
        let q = w - e * clamp(dot(w, e) / dot(e, e), 0.0, 1.0);
        d = min(d, dot(q, q));
        // Every edge to the right of the point turns inside to outside.
        if ((a.y > p.y) != (b.y > p.y) && p.x < a.x + e.x * (p.y - a.y) / e.y) {
            side = -side;
        }
        b = a;
    }
    return side * sqrt(d);
}

// The 4 x 4 Bayer matrix, 0 to 15.
fn bayer(c: vec2<u32>) -> f32 {
    let x = c.x ^ c.y;
    return f32(((x & 1u) << 3u) | ((c.y & 1u) << 2u) | (x & 2u) | ((c.y & 2u) >> 1u));
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let at = in.position.xy - u.rect.xy;
    let half = 0.5 * u.rect.z;
    let cell = floor(at / u.info.z);
    // The whole cell goes at once, the tips first.
    let out = min(length((cell + 0.5) * u.info.z - half) / half, 1.0);
    let stays = 0.6 * (bayer(vec2<u32>(cell)) + 0.5) / 16.0 + 0.4 * (1.0 - out);
    if (stays <= u.info.w) {
        return vec4<f32>(0.0);
    }
    let d = edge(at - half, half);
    let ink = mix(u.fill, u.line, clamp(0.5 + d + u.info.y, 0.0, 1.0));
    return ink * clamp(0.5 - d, 0.0, 1.0);
}
