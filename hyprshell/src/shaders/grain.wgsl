// The slider: rows of small dots, and necks between those that have grown
// together. One draw for all of them; which dot is what comes from
// `hyprshell_core::grain`. Same conventions as swirl.wgsl.

struct Uniforms {
    // Widget rectangle in physical pixels of the render target.
    rect: vec4<f32>,
    // Pitch in logical px, rows, columns, and physical px per logical px.
    grid: vec4<f32>,
    // Premultiplied: the bar, the middle of the gradient, its end.
    bar: vec4<f32>,
    mid: vec4<f32>,
    end: vec4<f32>,
    // Per dot, column by column: its radius in 255ths of a whole one, its
    // color step in 255ths from bit 8, bit 16 when it has grown together
    // with the dot to its right, bit 17 with the one below.
    dots: array<vec4<u32>, 256>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;

// A dot's radius and the control point of a neck, as in `grain.rs`.
const RADIUS: f32 = 0.44;
const NECK: f32 = 0.4;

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

fn dot_at(x: i32, y: i32) -> u32 {
    if (x < 0 || y < 0 || x >= i32(u.grid.z) || y >= i32(u.grid.y)) {
        return 0u;
    }
    let i = u32(x) * u32(u.grid.y) + u32(y);
    return u.dots[i / 4u][i % 4u];
}

// How much of a pixel a neck covers. `along` is 0 to 1 from one centre to
// the next, `across` is from its axis, both in pitches. Its edge is the
// prototype's quadratic curve.
fn neck(along: f32, across: f32, px: f32) -> f32 {
    let half = RADIUS * (1.0 - 2.0 * along * (1.0 - along) * (1.0 - NECK));
    return clamp((half - abs(across)) * px + 0.5, 0.0, 1.0);
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    // Physical px per pitch.
    let px = u.grid.x * u.grid.w;
    let q = (in.position.xy - u.rect.xy) / px;
    let cell = floor(q);
    let c = vec2<i32>(cell);
    // From the middle of the dot, in pitches.
    let f = q - cell - 0.5;
    let d = dot_at(c.x, c.y);
    let scale = f32(d & 255u) / 255.0;
    let t = f32((d >> 8u) & 255u) / 255.0;
    var cover = 0.0;
    if (scale > 0.0) {
        cover = clamp((RADIUS * scale - length(f)) * px + 0.5, 0.0, 1.0);
    }
    // A neck starts at this dot or at the one before it. A dot with a neck
    // has the bar's color, so one color does for both. The prototype paints
    // necks and dots over each other, which makes their shared edge a
    // little bolder: what is left open is multiplied, as there.
    var open = 1.0 - cover;
    let before = select(dot_at(c.x - 1, c.y), d, f.x >= 0.0);
    if ((before & 0x10000u) != 0u) {
        open *= 1.0 - neck(fract(f.x + 1.0), f.y, px);
    }
    let above = select(dot_at(c.x, c.y - 1), d, f.y >= 0.0);
    if ((above & 0x20000u) != 0u) {
        open *= 1.0 - neck(fract(f.y + 1.0), f.x, px);
    }
    let color = select(mix(u.mid, u.end, (t - 0.4) / 0.6), mix(u.bar, u.mid, t / 0.4), t < 0.4);
    return color * (1.0 - open);
}
