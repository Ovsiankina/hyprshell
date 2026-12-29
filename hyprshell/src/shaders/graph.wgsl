// A dot matrix: a minute of history or a heartbeat. Big dots where a column is
// lit and small ones elsewhere. Same conventions as swirl.wgsl.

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
    // Per column a byte each: the first row that is lit, the one after the
    // last, how large its dots are of 255, and 1 when it is critical.
    columns: array<vec4<u32>, 256>,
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
    let i = min(u32(cell.x), 1023u);
    let column = u.columns[i / 4u][i % 4u];
    let row = select(u.grid.y - 1.0 - cell.y, cell.y, u.grid.z > 0.5);
    let on = row >= f32(column & 255u) && row < f32((column >> 8u) & 255u);
    // Two pixels have no middle one: a dot there would be four pale pixels.
    let tiny = abs(u.grid.x * s - 2.0) < 0.01;
    let middle = select(0.5, 0.25, tiny);
    let large = select(0.41, 0.5, tiny) * f32((column >> 16u) & 255u) / 255.0;
    let r = select(0.15, large, on);
    let d = (r - length(p - cell - middle)) * u.grid.x;
    let color = select(u.unlit, select(u.lit, u.hot, column >> 24u == 1u), on);
    return color * clamp(d * s + 0.5, 0.0, 1.0);
}
