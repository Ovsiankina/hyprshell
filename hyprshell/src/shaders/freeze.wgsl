// The frozen screen: the picture of the output, dimmed but for a hole. The
// hole is given in pixels of the picture, so what is bright is exactly what
// the picture will have.

struct Uniforms {
    // Widget rectangle in physical pixels of the render target.
    rect: vec4<f32>,
    // The hole: left, top, right, bottom, in pixels of the picture.
    hole: vec4<f32>,
    // Premultiplied: what the rest is dimmed with.
    scrim: vec4<f32>,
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

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    // One pixel of the picture per pixel of the screen when the two have the
    // same size, which is the rule; the nearest one otherwise.
    let size = vec2<f32>(textureDimensions(picture));
    let p = floor((in.position.xy - u.rect.xy) / u.rect.zw * size);
    let c = textureLoad(picture, vec2<i32>(clamp(p, vec2<f32>(0.0), size - 1.0)), 0);
    if (all(p >= u.hole.xy) && all(p < u.hole.zw)) { return c; }
    return vec4<f32>(c.rgb * (1.0 - u.scrim.a) + u.scrim.rgb, 1.0);
}
