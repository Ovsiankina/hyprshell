// A minute of history as a dot matrix: one column per value, big dots up to
// it and small ones above. Same conventions as swirl.wgsl.

struct Uniforms {
    // Widget rectangle in physical pixels of the render target.
    rect: vec4<f32>,
    // Pitch in logical px, rows, 1 when the columns hang from the top, and
    // physical px per logical px.
    grid: vec4<f32>,
    // Premultiplied: a lit dot, one of a critical column, one that is off.
    lit: vec4<f32>,
    hot: vec4<f32>,
    unlit: vec4<f32>,
    // Per column how many dots are lit, plus 256 when it is critical.
    columns: array<vec4<u32>, 20>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;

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
    let s = u.grid.w;
    let p = max((in.position.xy - u.rect.xy) / s / u.grid.x, vec2<f32>(0.0));
    let cell = floor(p);
    let i = min(u32(cell.x), 79u);
    let column = u.columns[i / 4u][i % 4u];
    let row = select(u.grid.y - 1.0 - cell.y, cell.y, u.grid.z > 0.5);
    let on = row < f32(column & 255u);
    let r = select(0.15, 0.41, on);
    let d = (r - length(p - cell - 0.5)) * u.grid.x;
    let color = select(u.unlit, select(u.lit, u.hot, column > 255u), on);
    return color * clamp(d * s + 0.5, 0.0, 1.0);
}
