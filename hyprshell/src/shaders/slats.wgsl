// A picture over the whole output, seen through up to two windows. In each it
// arrives in slats: one from the top, the next from the bottom, one after
// another from the left.

struct Uniforms {
    // The output in physical pixels of the render target.
    rect: vec4<f32>,
    // Physical px per logical px; milliseconds since the start; how long each
    // slat takes, and how long after the first one the last one starts.
    time: vec4<f32>,
    // The windows in logical px: x, y, width, height. Width 0 for none.
    windows: array<vec4<f32>, 2>,
    // Of each: slats, how much later it starts, and whether its top and its
    // bottom corners are round.
    shape: array<vec4<f32>, 2>,
    // Corner radius (x, y) in logical px.
    corner: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(1) @binding(0) var picture: texture_2d<f32>;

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

// How much of this window's picture is at `p`.
fn covered(window: vec4<f32>, shape: vec4<f32>, p: vec2<f32>) -> f32 {
    let q = p - window.xy;
    let size = window.zw;
    if (any(q < vec2<f32>(0.0)) || any(q >= size)) { return 0.0; }
    let slat = min(floor(q.x / size.x * shape.x), shape.x - 1.0);
    let t = clamp((u.time.y - shape.y - slat / max(shape.x - 1.0, 1.0) * u.time.w) / u.time.z, 0.0, 1.0);
    let long = (1.0 - pow(1.0 - t, 3.0)) * size.y;
    let edge = select(size.y - q.y, q.y, slat % 2.0 == 0.0);
    var c = clamp((long - edge) * u.time.x + 0.5, 0.0, 1.0) * step(0.0001, t);
    if (t >= 1.0) { c = 1.0; }
    let r = u.corner.xy;
    let top = q.y < size.y * 0.5;
    let e = vec2<f32>(min(q.x, size.x - q.x), select(size.y - q.y, q.y, top));
    if (select(shape.w, shape.z, top) > 0.0 && e.x < r.x && e.y < r.y) {
        let n = (r - e) / r;
        let l = max(length(n), 0.0001);
        c *= clamp((1.0 - l) * l / length(n / r) * u.time.x + 0.5, 0.0, 1.0);
    }
    return c;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let at = in.position.xy - u.rect.xy;
    // One pixel of the picture per pixel of the screen when the two have the
    // same size, which is the rule; the nearest one otherwise.
    let size = vec2<f32>(textureDimensions(picture));
    let texel = clamp(floor(at / u.rect.zw * size), vec2<f32>(0.0), size - 1.0);
    let c = textureLoad(picture, vec2<i32>(texel), 0);
    let p = at / u.time.x;
    return c * max(covered(u.windows[0], u.shape[0], p), covered(u.windows[1], u.shape[1], p));
}
