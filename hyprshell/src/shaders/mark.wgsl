// A mark that arrives or leaves broken. `fs_cut` makes the next picture out
// of the last one: blocks slip, land or go, slices of the mark come in over
// it. `fs_show` puts the picture on the surface, with a red and a cyan copy
// pulled out from under it. Lengths are logical px, textures physical ones.

struct Uniforms {
    // The widget in physical pixels of the render target; for `fs_show`.
    rect: vec4<f32>,
    // Physical px per logical px; 1 for the plain mark; how many slices.
    scale: vec4<f32>,
    // Premultiplied: the mark's own, red, cyan.
    inks: array<vec4<f32>, 3>,
    // A block's width and height, and how many are in a row.
    grid: vec4<f32>,
    // Top, bottom, shift, ink; plus 10 for one that clears what it covers.
    slices: array<vec4<f32>, 9>,
    // `fs_cut`: what happens to a block (0 stay, 1 land, 2 wipe, 3 drag) and
    // from how far away. `fs_show`: the end of a band and its shift.
    list: array<vec4<f32>, 400>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var mask: texture_2d<f32>;
@group(0) @binding(2) var last: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32(i32(i & 1u) * 4 - 1), f32(i32(i >> 1u) * 4 - 1), 0.0, 1.0);
}

fn inside(p: vec2<i32>, size: vec2<u32>) -> bool {
    return p.x >= 0 && p.y >= 0 && p.x < i32(size.x) && p.y < i32(size.y);
}

fn mark(p: vec2<i32>) -> f32 {
    if (!inside(p, textureDimensions(mask))) { return 0.0; }
    return textureLoad(mask, p, 0).r;
}

fn picture(p: vec2<i32>) -> vec4<f32> {
    if (!inside(p, textureDimensions(last))) { return vec4<f32>(0.0); }
    return textureLoad(last, p, 0);
}

fn over(top: vec4<f32>, below: vec4<f32>) -> vec4<f32> {
    return top + below * (1.0 - top.a);
}

fn px(logical: f32) -> i32 {
    return i32(round(logical * u.scale.x));
}

@fragment
fn fs_cut(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(position.xy);
    let at = position.xy / u.scale.x;
    let cell = vec2<u32>(at / u.grid.xy);
    let block = u.list[min(cell.y * u32(u.grid.z) + cell.x, 399u)];
    var c = picture(p);
    if (block.x == 1.0) {
        c = u.inks[0] * mark(p);
    } else if (block.x == 2.0) {
        c = vec4<f32>(0.0);
    } else if (block.x == 3.0) {
        c = over(picture(p - vec2<i32>(px(block.y), px(block.z))), c);
    }
    for (var i = 0u; i < u32(u.scale.z); i++) {
        let s = u.slices[i];
        if (at.y < s.x || at.y >= s.y) { continue; }
        if (s.w >= 10.0) { c = vec4<f32>(0.0); }
        c = over(u.inks[u32(s.w) % 10u] * mark(p - vec2<i32>(px(s.z), 0)), c);
    }
    return c;
}

@fragment
fn fs_show(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = position.xy - u.rect.xy;
    let p = vec2<i32>(floor(at));
    if (u.scale.y == 1.0) { return u.inks[0] * mark(p); }
    var i = 0u;
    while (i < 39u && at.y / u.scale.x >= u.list[i].x) { i++; }
    let shift = vec2<i32>(px(u.list[i].y), 0);
    let red = u.inks[1] * picture(p + shift).a;
    let cyan = u.inks[2] * picture(p - shift).a;
    return over(picture(p), over(cyan, red));
}
