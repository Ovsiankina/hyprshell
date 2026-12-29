// The dot field. One quad over the field, premultiplied output, no texture.
// Same conventions as swirl.wgsl and plate.wgsl. Lengths inside are in cells:
// 1 = one pitch. The CPU sends where the dots are, the shader only draws them.

const REST: f32 = 0.41;   // radius of every dot

struct Uniforms {
    // Field rectangle in physical pixels of the render target. The quad has to
    // cover exactly this. No dot ever leaves it.
    rect: vec4<f32>,
    // `plate`, premultiplied.
    color: vec4<f32>,
    // Physical px per cell, number of dots, number of links, unused.
    info: vec4<f32>,
    // Center x, y.
    dots: array<vec4<f32>, 40>,
    // Middle between the two dots x, y, then the unit direction from one to the other.
    link_a: array<vec4<f32>, 40>,
    // Half their distance, then h and R from neck() in living.rs, unused.
    link_b: array<vec4<f32>, 40>,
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

fn turn(a: vec2<f32>, b: vec2<f32>) -> f32 {
    return a.x * b.y - a.y * b.x;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let p = (in.position.xy - u.rect.xy) / u.info.x;
    var d = 9.0;                       // distance to the nearest edge, negative inside
    var n = vec2<f32>(0.0, 0.0);       // where that edge faces

    // Two linked dots and the neck between them are one shape.
    for (var i = 0; i < i32(u.info.z); i++) {
        let a = u.link_a[i];
        let b = u.link_b[i];
        let along = a.zw;
        let across = vec2<f32>(-along.y, along.x);
        let v = p - a.xy;
        var q = vec2<f32>(dot(v, along), dot(v, across));
        let side = select(1.0, -1.0, q.y < 0.0);
        q.y *= side;                   // both sides of the neck are the same
        let c = vec2<f32>(0.0, b.y);
        let l = vec2<f32>(-b.x, 0.0);
        let r = vec2<f32>(b.x, 0.0);
        var g: vec2<f32>;
        var f: f32;
        if (turn(c - l, q - l) <= 0.0 && turn(c - r, q - r) >= 0.0) {
            g = c - q;                 // between the dots: outside the neck circle is inside the neck
            f = b.z - length(g);
        } else {
            g = q - select(r, l, q.x < 0.0);
            f = length(g) - REST;
        }
        g = normalize(g + 1e-6);
        let m = along * g.x + across * g.y * side;
        // Round the corner where two necks leave one dot. Where both follow the
        // same edge, k is 0 and the dot keeps its size.
        let k = 0.22 * clamp(1.0 - dot(m, n), 0.0, 1.0) + 1e-5;
        let h = clamp(0.5 + 0.5 * (d - f) / k, 0.0, 1.0);
        d = mix(d, f, h) - k * h * (1.0 - h);
        n = normalize(mix(n, m, h) + 1e-6);
    }
    for (var i = 0; i < i32(u.info.y); i++) {
        d = min(d, distance(p, u.dots[i].xy) - REST);
    }
    return u.color * clamp(0.5 - d * u.info.x, 0.0, 1.0);
}
