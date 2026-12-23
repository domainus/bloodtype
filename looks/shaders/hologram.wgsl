// A hologram: one glowing hue, bright edges, bands of light running up the surface, a
// flicker, and the picture splitting now and then.
// @param hue = "#38e8ff"
// @param bands = 0.6
// @param speed = 1.0
// @param flicker = 0.12
// @param split = 2.0

fn holo_hash(x: f32) -> f32 {
    return fract(sin(x * 91.7) * 43758.5453);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let t = u_rune.time;
    let size = max(u_rune.size, vec2<f32>(1.0));
    let glitch = step(0.93, holo_hash(floor(t * 8.0)));
    let off = (p_split() + glitch * 6.0) / size.x;
    let a = rune_sample_srgb(in.uv - vec2<f32>(off, 0.0));
    let b = rune_sample_srgb(in.uv + vec2<f32>(off, 0.0));
    let src = rune_sample_srgb(in.uv);
    let l = max(dot(src.rgb, vec3<f32>(0.3, 0.59, 0.11)), max(a.r, b.b) * 0.6);
    let pt = in.uv * size;
    let band = 0.5 + 0.5 * sin(pt.y * 0.35 - t * 6.0 * p_speed());
    let sweep = exp(-pow(fract(in.uv.y + t * 0.15 * p_speed()) - 0.5, 2.0) * 60.0);
    var rgb = p_hue().rgb * (0.25 + 1.1 * l) * (1.0 - p_bands() * 0.5 * band) + sweep * 0.25 * p_hue().rgb;
    let edge = min(min(in.uv.x, 1.0 - in.uv.x) * size.x, min(in.uv.y, 1.0 - in.uv.y) * size.y);
    rgb += p_hue().rgb * exp(-edge / 6.0) * 0.6;
    rgb *= 1.0 - p_flicker() * holo_hash(floor(t * 24.0));
    let alpha = max(src.a, max(a.a, b.a)) * (0.82 + 0.18 * band);
    return rune_from_srgb(vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), alpha));
}
