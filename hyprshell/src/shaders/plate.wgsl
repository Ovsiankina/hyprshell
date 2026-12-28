// One flat piece of the sheet: a rectangle with elliptical corners, two
// optional slits and an inset on each side. iced's own borders have circular
// corners only, so every plate, tab, tag and row highlight goes through this.
// Same conventions as swirl.wgsl.

struct Uniforms {
    // Widget rectangle in physical pixels of the render target.
    rect: vec4<f32>,
    // Premultiplied.
    color: vec4<f32>,
    // Corner radii in logical px: top left, top right, bottom right, bottom left.
    radii_x: vec4<f32>,
    radii_y: vec4<f32>,
    // How much is cut from the top, right, bottom and left, in logical px.
    inset: vec4<f32>,
    // Slits: x and width of the first, x and width of the second, logical px.
    slits: vec4<f32>,
    // Physical px per logical px; the width of the outline in logical px, or
    // 0 for a filled plate; then unused.
    scale: vec4<f32>,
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

fn slit(x: f32, at: f32, width: f32, s: f32) -> f32 {
    if (width <= 0.0) { return 0.0; }
    return clamp(min(x - at, at + width - x) * s + 0.5, 0.0, 1.0);
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let s = u.scale.x;
    let size = u.rect.zw / s;
    let p = (in.position.xy - u.rect.xy) / s;
    let left = p.x < size.x * 0.5;
    let top = p.y < size.y * 0.5;
    let i = select(select(2, 3, left), select(1, 0, left), top);
    let r = vec2<f32>(u.radii_x[i], u.radii_y[i]);
    let q = vec2<f32>(select(size.x - p.x, p.x, left), select(size.y - p.y, p.y, top));
    var d = min(q.x, q.y);
    if (r.x > 0.0 && r.y > 0.0 && q.x < r.x && q.y < r.y) {
        let e = (r - q) / r;
        let l = max(length(e), 0.0001);
        d = min(d, (1.0 - l) * l / length(e / r));
    }
    let cut = min(min(p.y - u.inset.x, size.x - u.inset.y - p.x), min(size.y - u.inset.z - p.y, p.x - u.inset.w));
    let open = 1.0 - max(slit(p.x, u.slits.x, u.slits.y, s), slit(p.x, u.slits.z, u.slits.w, s));
    // An outline keeps only what is this close to the edge.
    let ring = select(1.0, clamp((u.scale.y - d) * s + 0.5, 0.0, 1.0), u.scale.y > 0.0);
    return u.color * clamp(d * s + 0.5, 0.0, 1.0) * clamp(cut * s + 0.5, 0.0, 1.0) * open * ring;
}
