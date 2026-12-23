// Lays one texture of the window's size on another, inside a rounded clip: how a surface comes back
// from its own texture once its shader has drawn it (`looks_plan.h`).
struct Copy {
    // x: 0 as it is, 1 linear light to sRGB, 2 sRGB to linear light. Both sides premultiplied.
    mode: vec4<f32>,
    clip: vec4<f32>,
    radii: vec4<f32>,
}
@group(0) @binding(0) var t_src: texture_2d<f32>;
@group(0) @binding(1) var s_src: sampler;
@group(0) @binding(2) var<uniform> copy: Copy;

@vertex
fn copy_vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

fn inside(p: vec2<f32>) -> f32 {
    let half_size = (copy.clip.zw - copy.clip.xy) * 0.5;
    let q = p - copy.clip.xy - half_size;
    let left = select(copy.radii.x, copy.radii.w, q.y > 0.0);
    let right = select(copy.radii.y, copy.radii.z, q.y > 0.0);
    let r = min(select(left, right, q.x > 0.0), min(half_size.x, half_size.y));
    let d = abs(q) - half_size + vec2<f32>(r);
    return clamp(0.5 - (min(max(d.x, d.y), 0.0) + length(max(d, vec2<f32>(0.0))) - r), 0.0, 1.0);
}

@fragment
fn copy_fragment(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = textureSampleLevel(t_src, s_src, pos.xy / vec2<f32>(textureDimensions(t_src)), 0.0);
    if (c.a <= 0.0) { return c; }
    let v = c.rgb / c.a;
    var rgb = v;
    if (copy.mode.x > 1.5) {
        rgb = select(pow((v + 0.055) / 1.055, vec3<f32>(2.4)), v / 12.92, v <= vec3<f32>(0.04045));
    } else if (copy.mode.x > 0.5) {
        rgb = select(1.055 * pow(v, vec3<f32>(1.0 / 2.4)) - 0.055, v * 12.92, v <= vec3<f32>(0.0031308));
    }
    return vec4<f32>(rgb * c.a, c.a) * inside(pos.xy);
}
